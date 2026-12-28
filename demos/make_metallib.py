# pack.py out.metallib in.bc name:stage... - a minimal metallib for testing
import struct,sys
out,bc,*fns=sys.argv[1:]; code=open(bc,'rb').read(); code+=b'\0'*(-len(code)%16)
lst=struct.pack('<I',len(fns))
for i,f in enumerate(fns):
    n,s=f.split(':'); n=n.encode()+b'\0'
    t=b'NAME'+struct.pack('<H',len(n))+n+b'TYPE'+struct.pack('<HB',1,int(s))+b'MDSZ'+struct.pack('<HQ',8,len(code))+b'OFFT'+struct.pack('<HQQQ',24,0,0,0)+b'ENDT'
    lst+=struct.pack('<I',len(t)+4)+t
total=0x58+len(lst)+len(code)
h=b'MTLB'+b'\0'*12+struct.pack('<9Q',total,0x58,len(lst),0,0,0,0,0x58+len(lst),len(code))
open(out,'wb').write(h+lst+code)
