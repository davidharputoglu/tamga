"""Images de disque d'essai pour les tests (test-graveur.yml) : disque de fichiers en .cue/.bin (mode 1 brut),
image Nero (disque de fichiers), CD mixte en .cue (données + 2 pistes de musique), CloneCD (disque de fichiers).
Usage : disc_test_images.py <image.iso> <dossier>."""
import sys, os, struct
iso = open(sys.argv[1], 'rb').read()
out = sys.argv[2]
os.makedirs(out, exist_ok=True)
def raw(data):
    v = bytearray()
    for i in range(0, len(data), 2048):
        s = bytearray(2352)
        s[1:11] = b'\xff' * 10
        s[15] = 1
        s[16:2064] = data[i:i + 2048].ljust(2048, b'\0')
        v += s
    return bytes(v)
def audio(n, seed):
    v = bytearray()
    for i in range(n * 588):
        x = (i * 7 + seed) & 0xffff
        v += struct.pack('<HH', x, (x + 1) & 0xffff)
    return bytes(v)
def msf(n):
    return '%02d:%02d:%02d' % (n // 75 // 60, n // 75 % 60, n % 75)
# 1) .cue/.bin, disque de fichiers.
open(f'{out}/Jeu.bin', 'wb').write(raw(iso))
open(f'{out}/Jeu.cue', 'w').write('FILE "Jeu.bin" BINARY\n  TRACK 01 MODE1/2352\n    INDEX 01 00:00:00\n')
# 2) Nero, disque de fichiers (DAO, 150 secteurs de prégap).
body = b'\0' * (150 * 2048) + iso
daox = struct.pack('>I', 0) + b'0' * 13 + bytes([0, 0, 0, 1, 1])
daox += b'\0' * 12 + struct.pack('>HBBH', 2048, 0, 0, 0) + struct.pack('>QQQ', 0, 150 * 2048, len(body))
foot = len(body)
blob = body + b'CUEX' + struct.pack('>I', 16) + b'\0' * 16 + b'DAOX' + struct.pack('>I', len(daox)) + daox + b'SINF' + struct.pack('>I', 4) + struct.pack('>I', 1) + b'END!' + struct.pack('>I', 0) + b'NER5' + struct.pack('>Q', foot)
open(f'{out}/Sauvegarde.nrg', 'wb').write(blob)
# 3) CD mixte : données + 2 pistes de musique (5 s et 6 s), prégap de 2 s avant la piste 2.
a1, a2 = audio(375, 3), audio(450, 9)
data = raw(iso)
n = len(data) // 2352
open(f'{out}/Mixte.bin', 'wb').write(data + b'\0' * (150 * 2352) + a1 + a2)
open(f'{out}/Mixte.cue', 'w').write(
    'FILE "Mixte.bin" BINARY\n  TRACK 01 MODE1/2352\n    INDEX 01 00:00:00\n'
    f'  TRACK 02 AUDIO\n    INDEX 00 {msf(n)}\n    INDEX 01 {msf(n + 150)}\n'
    f'  TRACK 03 AUDIO\n    INDEX 01 {msf(n + 150 + 375)}\n')
open(f'{out}/piste2.raw', 'wb').write(a1)
open(f'{out}/piste3.raw', 'wb').write(a2)
# 4) CloneCD, disque de fichiers.
open(f'{out}/Copie.img', 'wb').write(data)
open(f'{out}/Copie.ccd', 'w').write('[CloneCD]\nVersion=3\n[Disc]\nTocEntries=2\nSessions=1\nDataTracksScrambled=0\n'
    '[Entry 0]\nSession=1\nPoint=0x01\nControl=0x04\nPLBA=0\n[Entry 1]\nSession=1\nPoint=0xa2\nControl=0x04\nPLBA=%d\n'
    '[TRACK 1]\nMODE=1\nINDEX 1=0\n' % n)
print('ok', n, 'secteurs')

# --- 0.1.35 : Alcohol (.mds/.mdf), DiscJuggler (.cdi), UltraISO (.isz), ECM ---------------------
import zlib

def mds(data_sectors, mdf_name):
    """Un .mds d'Alcohol 120 % (version 1) : une piste de données mode 1 (2048 octets)."""
    m = bytearray(88)
    m[0:16] = b'MEDIA DESCRIPTOR'; m[16] = 1; m[17] = 5
    m[20:22] = struct.pack('<H', 1)
    sessions_at = 88
    m[80:84] = struct.pack('<I', sessions_at)
    blocks_at = sessions_at + 24
    s = bytearray(24)
    s[8:10] = struct.pack('<H', 1); s[10] = 4
    s[12:14] = struct.pack('<H', 1); s[14:16] = struct.pack('<H', 1)
    s[20:24] = struct.pack('<I', blocks_at)
    m += s
    extra_at = blocks_at + 4 * 80
    footer_at = extra_at + 8
    name_at = footer_at + 16
    def block(mode, point, ctl, extra, size, files):
        b = bytearray(80)
        b[0] = mode; b[2] = ctl; b[4] = point
        b[12:16] = struct.pack('<I', extra); b[16:18] = struct.pack('<H', size)
        b[48:52] = struct.pack('<I', files); b[52:56] = struct.pack('<I', footer_at if files else 0)
        return bytes(b)
    m += block(0, 0xA0, 0x14, 0, 0, 0) + block(0, 0xA1, 0x14, 0, 0, 0) + block(0, 0xA2, 0x14, 0, 0, 0)
    m += block(0xAA, 1, 0x14, extra_at, 2048, 1)
    m += struct.pack('<II', 150, data_sectors)
    m += struct.pack('<IIII', name_at, 0, 0, 0)
    m += mdf_name.encode() + b'\0'
    return bytes(m)

sectors = len(iso) // 2048
open(f'{out}/Alcohol.mdf', 'wb').write(iso)
open(f'{out}/Alcohol.mds', 'wb').write(mds(sectors, '*.mdf'))

def cdi(data, mode, read_mode, pregap, length):
    """Une image DiscJuggler 3.5 d'une piste (description à la fin du fichier)."""
    d = bytearray([1]) + bytes([0, 1]) + bytes(13)
    def header(d):
        d += bytes([0xFF, 0xFF, 0, 0, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 1])
        d += bytes([9]) + b'essai.cdi' + bytes(29) + struct.pack('<H', 0x98)
    header(d)
    d += struct.pack('<H', 2) + struct.pack('<II', pregap, length - pregap) + struct.pack('<I', 0) + bytes(2)
    d += struct.pack('<I', mode) + bytes(4) + struct.pack('<III', 0, 0, 0) + struct.pack('<I', length) + bytes(16)
    d += struct.pack('<II', read_mode, 4) + bytes(9) + bytes(12) + struct.pack('<I', 0) + bytes(99)
    d += bytes(15)
    header(d)
    d += bytes(51)
    return data + bytes(d) + struct.pack('<II', 0x80000006, len(d) + 8)

open(f'{out}/Dreamcast.cdi', 'wb').write(cdi(b'\0' * (150 * 2352) + raw(iso), 1, 2, 150, 150 + sectors))

def isz(data, block=32768):
    """Une image UltraISO : morceaux compressés zlib, table brouillée."""
    chunks = []
    for i in range(0, len(data), block):
        part = data[i:i + block]
        chunks.append((0, b'') if part.count(0) == len(part) else (2, zlib.compress(part)))
    table = bytearray()
    for k, c in chunks:
        table += struct.pack('<I', (k << 22) | len(c))[:3]
    sig = b'IsZ!'
    table = bytes(b ^ (~sig[i % 4] & 0xFF) for i, b in enumerate(table))
    h = bytearray(64)
    h[0:4] = sig; h[4] = 64; h[5] = 1
    h[10:12] = struct.pack('<H', 2048); h[12:16] = struct.pack('<I', len(data) // 2048)
    h[25:29] = struct.pack('<I', len(chunks)); h[29:33] = struct.pack('<I', block); h[33] = 3
    h[35:39] = struct.pack('<I', 64); h[43:47] = struct.pack('<I', 64 + len(table))
    return bytes(h) + table + b''.join(c for _, c in chunks)

open(f'{out}/Archive.isz', 'wb').write(isz(iso))

# ECM : secteurs mode 1 complets (avec leurs codes EDC/ECC), dont le .ecm ne garde que les données.
EDC = []
for i in range(256):
    e = i
    for _ in range(8):
        e = (e >> 1) ^ (0xD8018001 if e & 1 else 0)
    EDC.append(e)
F, B = [0] * 256, [0] * 256
for i in range(256):
    j = (i << 1) ^ (0x11D if i & 0x80 else 0)
    F[i] = j & 0xFF
    B[(i ^ j) & 0xFF] = i

def edc(data):
    e = 0
    for b in data:
        e = (e >> 8) ^ EDC[(e ^ b) & 0xFF]
    return e

def ecc_block(s, major_count, minor_count, major_mult, minor_inc, dest):
    size = major_count * minor_count
    for major in range(major_count):
        index = (major >> 1) * major_mult + (major & 1)
        a = b = 0
        for _ in range(minor_count):
            v = s[12 + index]
            index += minor_inc
            if index >= size:
                index -= size
            a ^= v; b ^= v; a = F[a]
        a = B[F[a] ^ b]
        s[dest + major] = a
        s[dest + major + major_count] = a ^ b

def sector(lba, data):
    bcd = lambda n: (n // 10) << 4 | (n % 10)
    s = bytearray(2352)
    s[1:11] = b'\xff' * 10
    s[12:15] = bytes([bcd(lba // 4500), bcd(lba // 75 % 60), bcd(lba % 75)]); s[15] = 1
    s[16:2064] = data
    s[0x810:0x814] = struct.pack('<I', edc(s[0:0x810]))
    ecc_block(s, 86, 24, 2, 86, 0x81C)
    ecc_block(s, 52, 43, 86, 88, 0x8C8)
    return bytes(s)

def ecm_count(kind, count):
    n = count - 1
    c = (kind & 3) | ((n & 0x1F) << 2)
    n >>= 5
    out = bytearray()
    if n:
        c |= 0x80
    out.append(c)
    while n:
        d = n & 0x7F
        n >>= 7
        out.append(d | (0x80 if n else 0))
    return bytes(out)

full = b''.join(sector(150 + i, iso[i * 2048:(i + 1) * 2048]) for i in range(sectors))
e = bytearray(b'ECM\0') + ecm_count(1, sectors)
for i in range(sectors):
    e += full[i * 2352 + 12:i * 2352 + 15] + full[i * 2352 + 16:i * 2352 + 2064]
e += bytes([0xFC, 0xFF, 0xFF, 0xFF, 0x3F]) + struct.pack('<I', edc(full))
open(f'{out}/Codé.bin.ecm', 'wb').write(e)
open(f'{out}/Codé.cue', 'w', encoding='utf-8').write('FILE "Codé.bin" BINARY\n  TRACK 01 MODE1/2352\n    INDEX 01 00:00:00\n')
open(f'{out}/Codé-complet.bin', 'wb').write(full)
print('0.1.35 : .mds, .cdi, .isz, .ecm')

# --- 0.1.37 : .cso, .gz/.xz, PowerISO (.daa), gBurner (.gbi), MagicISO (.uif), Roxio (.c2d), Easy CD
# Creator (.cif), BlindWrite (.b6t) ---------------------------------------------------------------
import gzip, lzma

def deflate(data):
    c = zlib.compressobj(6, zlib.DEFLATED, -15)
    return c.compress(data) + c.flush()

def cso(data, block=2048):
    """CISO (PSP) : blocs compressés (deflate brut) ; un sur trois, et ceux qui ne rapetissent pas, tels quels."""
    n = (len(data) + block - 1) // block
    start = 24 + (n + 1) * 4
    index, body = [], bytearray()
    for i in range(n):
        part = data[i * block:(i + 1) * block]
        pos = start + len(body)
        z = deflate(part)
        if i % 3 == 2 or len(z) >= block:
            index.append(pos | 0x80000000); body += part
        else:
            index.append(pos); body += z
    index.append(start + len(body))
    return b'CISO' + struct.pack('<IQIBBH', 24, len(data), block, 1, 0, 0) + b''.join(struct.pack('<I', v) for v in index) + bytes(body)

open(f'{out}/Jeu.cso', 'wb').write(cso(iso))
open(f'{out}/Jeu.iso.gz', 'wb').write(gzip.compress(iso))
open(f'{out}/Jeu.iso.xz', 'wb').write(lzma.compress(iso))

# PowerISO / gBurner : en-tête de 76 octets, table des morceaux, morceaux.
DAA_PROPS = bytes([93, 0, 0, 1, 0])  # LZMA : lc=3 lp=0 pb=2, dictionnaire de 64 Kio

def daa_tables(password):
    """Tables de brouillage des morceaux, une par taille de bloc (1 à 128 octets)."""
    pw = password.encode()
    tables = []
    for num in range(1, 129):
        d = num * 2
        tmp = list(range(256))
        tab = [0] * 256
        if d <= 64:
            a = min(pw[0] >> 5, d - 1)
            for c in range(d):
                s = 0
                while s != 11:
                    a += 1
                    if a == d: a = 0
                    if tmp[a] != -1: s += 1
                tab[c] = a; tmp[a] = -1
            tables.append(tab); continue
        a = pw[0] >> 5
        tmp[a + 32] = -1; tab[0] = a + 32
        p = 1; s = 1
        while s < d - 32:
            c = 11
            if p < len(pw):
                c = pw[p] or 11; p += 1
            i = 0
            while i != c:
                a += 1
                if a == d: a = 32
                if tmp[a] != -1: i += 1
            tmp[a] = -1; tab[s] = a; s += 1
        i = pw[0] & 7 or 7
        while s < d:
            c = 0
            while c != i:
                a += 1
                if a == d: a = 0
                if tmp[a] != -1: c += 1
            tmp[a] = -1; tab[s] = a; s += 1
        tmp[:d] = tab[:d]
        i = pw[0] & 24
        if i:
            a = 0
            for s in range(d):
                c = 0
                while c != i:
                    a += 1
                    if a == d: a = 0
                    if tmp[a] != -1: c += 1
                tab[s] = tmp[a]; tmp[a] = -1
        tables.append(tab)
    return tables

def daa_crypt(tables, plain):
    """Brouillage (l'inverse de ce que fait le lecteur) : par blocs de 128 octets."""
    out = bytearray()
    for k in range(0, len(plain), 128):
        p = plain[k:k + 128]
        tab = tables[len(p) - 1]
        nib = lambda t: (p[t >> 1] >> 4) if t & 1 else (p[t >> 1] & 15)
        out += bytes(nib(tab[2 * i]) | nib(tab[2 * i + 1]) << 4 for i in range(len(p)))
    return bytes(out)

def daa(data, v2=False, x86=False, gbi=False, password=None):
    chunk = 16384
    parts = []
    for i in range(0, len(data), chunk):
        part = data[i:i + chunk]
        if v2:
            filters = ([{'id': lzma.FILTER_X86}] if x86 else []) + [{'id': lzma.FILTER_LZMA1, 'dict_size': 1 << 16, 'lc': 3, 'lp': 0, 'pb': 2}]
            z = lzma.compress(part, format=lzma.FORMAT_RAW, filters=filters)
            # Un morceau qui ne rapetisse pas est gardé tel quel (4 octets de plus, comme PowerISO).
            parts.append(z if len(z) < chunk else part + bytes(4))
        else:
            parts.append(deflate(part))
    desc = b''
    if password:
        tables = daa_tables(password)
        key = bytes((i * 37 + 11) & 0xFF for i in range(128))
        desc = struct.pack('<IIII', 3, 8 + 136, 0, zlib.crc32(key)) + daa_crypt(tables, key)
        parts = [daa_crypt(tables, p) for p in parts]
    if v2:
        bits = []
        for p in parts:
            l = len(p) - 5
            bits += [(l >> k) & 1 for k in range(22)] + [0, 0]
        table = bytearray()
        for i in range(0, len(bits), 8):
            table.append(sum(b << k for k, b in enumerate(bits[i:i + 8])))
    else:
        table = bytearray()
        for p in parts:
            table += bytes([len(p) >> 16 & 0xFF, len(p) & 0xFF, len(p) >> 8 & 0xFF])
    table_at = 76 + len(desc)
    body = b''.join(parts)
    h = bytearray(76)
    h[0:16] = (b'GBI' if gbi else b'DAA').ljust(16, b'\0')
    chunk_field = (1 | (1 << 23 if gbi else 0)) if v2 else chunk
    h[16:48] = struct.pack('<IIIIIIQ', table_at, 0x110 if v2 else 0x100, table_at + len(table), 1, 0, chunk_field, len(data))
    h[48:56] = struct.pack('<Q', 76 + len(desc) + len(table) + len(body))
    h[56] = 1
    h[61] = (12 << 3) | 2
    h[62] = 1 if x86 else 0
    h[63:68] = DAA_PROPS
    h[72:76] = struct.pack('<I', zlib.crc32(bytes(h[:72])))
    if gbi:
        # Table brouillée : (octet ^ taille/4) + premier octet du CRC de l'en-tête.
        d, c8 = (len(table) // 4) & 0xFF, h[72]
        table = bytes(((b ^ d) + c8) & 0xFF for b in table)
    return bytes(h) + desc + bytes(table) + body

open(f'{out}/PowerISO.daa', 'wb').write(daa(iso))
open(f'{out}/PowerISO2.daa', 'wb').write(daa(iso, v2=True, x86=True))
open(f'{out}/gBurner.gbi', 'wb').write(daa(iso, v2=True, gbi=True))
open(f'{out}/Secret.daa', 'wb').write(daa(iso, password='tamga'))

def uif(data, mixed=False):
    """MagicISO : blocs zlib de 16 secteurs (les blocs vides ne sont pas gardés), description à la fin ;
    `mixed` : disque mixte, dont les données sont une image Nero (complétée de zéros jusqu'au bout du secteur)."""
    if mixed:
        data = data + bytes(-len(data) % 2048)
    body, entries = bytearray(), bytearray()
    for i in range(0, len(data), 16 * 2048):
        part = data[i:i + 16 * 2048]
        if part.count(0) == len(part):
            entries += struct.pack('<QIIII', len(body), 0, i // 2048, len(part) // 2048, 3)
        else:
            z = zlib.compress(part)
            entries += struct.pack('<QIIII', len(body), len(z), i // 2048, len(part) // 2048, 5)
            body += z
    zl = zlib.compress(bytes(entries))
    blhr_at = len(body)
    body += b'blhr' + struct.pack('<III', len(zl) + 8, 1, len(entries) // 24) + zl
    if mixed:
        zm = zlib.compress(bytes(0x40))
        body += b'blms' + struct.pack('<III', len(zm) + 8, 1, 0x40) + zm
        body += b'blss' + struct.pack('<III', 12, 1, 0) + bytes(4)
    bbis = bytearray(64)
    bbis[0:4] = b'bbis'; bbis[4:8] = struct.pack('<I', 64)
    bbis[8:12] = struct.pack('<HH', 1, 9 if mixed else 8)
    bbis[16:24] = struct.pack('<II', len(data) // 2048, 2048)
    bbis[28:36] = struct.pack('<Q', blhr_at)
    return bytes(body + bbis)

vide = bytearray(iso)
vide[32 * 2048:48 * 2048] = bytes(16 * 2048)  # un bloc vide, si l'image est assez grande
vide = bytes(vide[:len(iso)])
open(f'{out}/MagicISO.uif', 'wb').write(uif(vide))
open(f'{out}/MagicISO-source.iso', 'wb').write(vide)
# Disque mixte : une image Nero dedans, avec l'erreur de MagicISO (fin de la piste au-delà des données).
daox_bad = daox[:-8] + struct.pack('>Q', len(body) + 4096)
nero = body + b'CUEX' + struct.pack('>I', 16) + b'\0' * 16 + b'DAOX' + struct.pack('>I', len(daox_bad)) + daox_bad + b'SINF' + struct.pack('>I', 4) + struct.pack('>I', 1) + b'END!' + struct.pack('>I', 0) + b'NER5' + struct.pack('>Q', foot)
open(f'{out}/MagicISO-Nero.uif', 'wb').write(uif(nero, mixed=True))

# Disques mixtes : données (mode 1, 2048 octets) puis musique avec 2 s de prégap.
a3 = audio(320, 5)

def c2d(entries, data):
    h = bytearray(196)
    h[0:27] = b'Roxio Image File Format 3.0'
    h[32:34] = struct.pack('<H', 196); h[50:52] = struct.pack('<H', len(entries)); h[56:60] = struct.pack('<I', 196)
    at = 196 + 44 * len(entries)
    for mode, size, first, last, offset, index, point in entries:
        e = bytearray(44)
        e[0:4] = struct.pack('<I', 44)
        e[4:24] = struct.pack('<IIQI', first, last, at + offset, size)
        e[36] = 4 if mode else 0; e[37] = 1; e[38] = point; e[39] = index; e[40] = mode
        h += e
    return bytes(h) + data

# Une entrée par piste : la piste 2 commence par ses 2 s de silence.
open(f'{out}/Roxio.c2d', 'wb').write(c2d([
    (1, 2048, 0, sectors - 1, 0, 1, 1),
    (0, 2352, sectors, sectors + 150 + 319, sectors * 2048, 1, 2),
], iso + bytes(150 * 2352) + a3))

def riff(kind, body):
    return b'RIFF' + struct.pack('<I', len(body) + 4) + kind + body + (b'\0' if len(body) % 2 else b'')

def cif(tracks):
    """Easy CD Creator : blocs RIFF « imag », « disc » (les pistes), « ofs  » (où sont les données)."""
    disc = bytearray(8) + struct.pack('<HHH', 16, 1, len(tracks)) + bytes(10)
    disc += struct.pack('<HH', 18, len(tracks)) + bytes(14)
    for ty, n, _ in tracks:
        l = 24 + 269 + 1 if ty == 0 else 24 + 272
        td = bytearray(l)
        td[0:2] = struct.pack('<H', l); td[4:8] = struct.pack('<I', n); td[10:12] = struct.pack('<H', ty)
        disc += td
    head = riff(b'imag', bytes(8))
    disc_block = riff(b'disc', bytes(disc))
    ofs_len = 12 + 10 + len(tracks) * 22
    at = len(head) + len(disc_block) + ofs_len + ofs_len % 2
    ofs, blocks = bytearray(8) + struct.pack('<H', len(tracks)), b''
    for ty, _, d in tracks:
        kind = b'adio' if ty == 0 else b'info'
        ofs += b'RIFF' + struct.pack('<I', len(d) + 4) + kind + struct.pack('<I', at + 8) + bytes(6)
        b = riff(kind, d)
        at += len(b); blocks += b
    return head + disc_block + riff(b'ofs ', bytes(ofs)) + blocks

open(f'{out}/EasyCD.cif', 'wb').write(cif([(1, sectors, iso), (0, 320, a3)]))

def b6t(data_sectors, audio_sectors, name):
    """BlindWrite 6 : description (pistes, morceaux de données), données à côté dans « name »."""
    d1 = bytearray(112)
    d1[32:36] = struct.pack('<HH', 8, 1)
    d1[86:88] = struct.pack('<H', 56)
    b = bytearray(b'BWT5 STREAM SIGN') + d1 + bytes(32 + 48) + b'ESSAI_TAMGA'.ljust(32)
    b += struct.pack('<IIIII', 10, 4, 0, 0, 0) + bytes(10 + 4 + 56)
    wide = name.encode('utf-16-le')
    b += struct.pack('<II', 2, 6) + 'D:\\'.encode('utf-16-le')
    # Les 2 s avant la piste 1 sont gardées dans le fichier de données (secteurs -150 à -1).
    lead = (data_sectors + 150) * 2048
    for kind, nbytes, offset, start, n in [(2, lead, 0, -150, data_sectors + 150),
                                           (0x8001, (audio_sectors + 150) * 2352, lead, data_sectors, audio_sectors + 150)]:
        b += struct.pack('<II', kind, nbytes) + bytes(16) + struct.pack('<I', offset) + bytes(12)
        b += struct.pack('<iiI', start, n, len(wide)) + wide + bytes(4)
    b += struct.pack('<HBBiiHH', 1, 3, 3, -150, data_sectors + audio_sectors + 150, 1, 2)
    def entry(kind, ctl, point, pregap, start, n):
        e = bytearray(64)
        e[0] = kind; e[10] = ctl; e[12] = point
        e[22:26] = struct.pack('<I', pregap); e[42:50] = struct.pack('<ii', start, n)
        return bytes(e) + (bytes(8) if kind not in (0, 6) else b'')
    b += entry(0, 0x14, 0xA0, 0, 0, 0) + entry(2, 0x14, 1, 150, -150, data_sectors + 150)
    b += entry(1, 0x10, 2, 150, data_sectors, audio_sectors + 150)
    return bytes(b + struct.pack('<I', 0) + b'BWT5 STREAM FOOT')

open(f'{out}/BlindWrite.b6t', 'wb').write(b6t(sectors, 320, 'BlindWrite.b00'))
open(f'{out}/BlindWrite.b00', 'wb').write(bytes(150 * 2048) + iso + bytes(150 * 2352) + a3)
open(f'{out}/musique3.raw', 'wb').write(a3)
print('0.1.37 : .cso, .gz, .xz, .daa, .gbi, .uif, .c2d, .cif, .b6t')
