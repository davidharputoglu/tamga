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
