import numpy as np,cv2
def faults(img):
    """Loose pieces and holes in a frame (full size)."""
    a=(img[...,3]>128).astype(np.uint8);n,l,st,_=cv2.connectedComponentsWithStats(a,connectivity=8)
    big=st[1:,4].max();loose=[int(x) for x in st[1:,4] if 60<x<big]
    n,l,st,_=cv2.connectedComponentsWithStats(1-a,connectivity=4);bg=l[0,0];holes=[(int(st[i,4]),int(st[i,0]),int(st[i,1])) for i in range(1,n) if i!=bg and st[i,4]>14]
    return loose,holes
