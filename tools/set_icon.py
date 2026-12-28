"""Вшиває іконку в exe: python set_icon.py app.ico program.exe"""
import ctypes as C, struct, sys
k = C.WinDLL("kernel32", use_last_error=True)
k.BeginUpdateResourceW.restype = C.c_void_p
k.UpdateResourceW.argtypes = [C.c_void_p, C.c_void_p, C.c_void_p, C.c_ushort, C.c_char_p, C.c_uint]
k.EndUpdateResourceW.argtypes = [C.c_void_p, C.c_int]
ico = open(sys.argv[1], "rb").read()
n = struct.unpack_from("<H", ico, 4)[0]
h = k.BeginUpdateResourceW(sys.argv[2], 0)
assert h, C.get_last_error()
grp = ico[:6]
for i in range(n):
    e = ico[6 + 16*i:22 + 16*i]; size, off = struct.unpack("<II", e[8:])
    assert k.UpdateResourceW(h, 3, i + 1, 0, ico[off:off+size], size)
    grp += e[:12] + struct.pack("<H", i + 1)
assert k.UpdateResourceW(h, 14, 1, 0, grp, len(grp))
assert k.EndUpdateResourceW(h, 0), C.get_last_error()