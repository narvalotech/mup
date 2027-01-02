import time, usb.core, usb.util

dev = usb.core.find(idVendor=0x2e8a, idProduct=0x000c)
intf = next(i for i in dev.get_active_configuration() if i.bInterfaceClass == 0xff)
out, inp = sorted(intf.endpoints(), key=lambda e: e.bEndpointAddress)[:2]

def cmd(*b):
    out.write(bytes(b))
    return inp.read(64, timeout=1000)

cmd(0x02, 0x01)                 # DAP_Connect, SWD
cmd(0x10, 0x00, 0x80, 0,0,0,0)  # nRESET low
time.sleep(0.1)
cmd(0x10, 0x80, 0x80, 0,0,0,0)  # release
cmd(0x03)                       # DAP_Disconnect
usb.util.dispose_resources(dev)
time.sleep(0.1)
