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
