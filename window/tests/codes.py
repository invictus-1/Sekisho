# Makes tests/codes.txt with OpenCV: QR codes drawn by another program, for the tests in src/code.rs.   python tests/codes.py
import cv2, os
E = cv2.QRCodeEncoder; out = ['# Made by codes.py with OpenCV %s: parts a side, the text (UTF-8, as hex), the parts (1 is dark, as hex)' % cv2.__version__]
long_ = 'The gate stays closed until somebody opens it. ' * 70
def one(text, **k):
    p = E.Params()
    for a, b in k.items(): setattr(p, a, b)
    g = E.create(p).encode(text)
    while (g[0] == 255).all(): g = g[1:-1, 1:-1]          # the light edge around it
    n = g.shape[0]; assert g.shape == (n, n) and n % 4 == 1, g.shape
    bits = ''.join('1' if v == 0 else '0' for v in g.flatten()); bits += '0' * (-len(bits) % 4)
    out.append('%d\t%s\t%s' % (n, text.encode('utf-8').hex(), ''.join('%x' % int(bits[i:i+4], 2) for i in range(0, len(bits), 4))))
levels = [cv2.QRCODE_ENCODER_CORRECT_LEVEL_L, cv2.QRCODE_ENCODER_CORRECT_LEVEL_M, cv2.QRCODE_ENCODER_CORRECT_LEVEL_Q, cv2.QRCODE_ENCODER_CORRECT_LEVEL_H]
for l in levels:
    one('12345678901', correction_level=l, mode=cv2.QRCODE_ENCODER_MODE_NUMERIC); one('SEKISHO 2027: 50% $*+-./', correction_level=l, mode=cv2.QRCODE_ENCODER_MODE_ALPHANUMERIC)
    one('https://example.org/gate?open=no&until=15', correction_level=l, mode=cv2.QRCODE_ENCODER_MODE_BYTE)
one('WIFI:T:WPA;S:Made up;P:not a real one;;'); one('関所 カメラ', mode=cv2.QRCODE_ENCODER_MODE_BYTE); one('Grüße, привет', mode=cv2.QRCODE_ENCODER_MODE_BYTE)
for v in range(1, 41):
    if v == 21: continue                                  # OpenCV can't read its own ones of this size: it draws a small square in the wrong place
    l = levels[v % 4]; n = 3000
    while n:                                               # as much as fits
        try: one(long_[:n], version=v, correction_level=l, mode=cv2.QRCODE_ENCODER_MODE_BYTE); break
        except (cv2.error, AssertionError, IndexError): n = n * 9 // 10
open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'codes.txt'), 'w', newline='\n').write('\n'.join(out) + '\n'); print(len(out) - 1, 'codes', sorted({l.split('\t')[0] for l in out[1:]}, key=int))
