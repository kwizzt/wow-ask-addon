"""A window named like the game that shows the addon's code, for the tests."""
import os
import sys
import tkinter

sys.path.insert(0, sys.argv[1])
import ask_claude as a

S = a.Screen
with open(sys.argv[2], encoding="utf-8", newline="") as f:
    data = f.read().encode("utf-8")
size = S.COLS // 8 * (S.ROWS - 1)
chunks = [data[i:i + size] for i in range(0, len(data), size)]
root = tkinter.Tk()
root.title("World of Warcraft")
root.geometry("1000x700+10+10")
canvas = tkinter.Canvas(root, width=1000, height=700, bg="#406040", highlightthickness=0)
canvas.pack()
pictures = []
for n, chunk in enumerate(chunks, 1):
    info = b"\x00\x07" + bytes([n, len(chunks)]) + len(chunk).to_bytes(2, "big")
    page = S.MARK + info + bytes.fromhex(a.checksum(info + chunk)) + chunk
    page = page.ljust(S.COLS * S.ROWS // 8, b"\0")
    bits = "".join(format(b, "08b") for b in page)
    rows = [" ".join(("#f0f0f0" if b == "1" else "#101010") for b in bits[r * S.COLS:(r + 1) * S.COLS] for _ in range(S.CELL))
            for r in range(S.ROWS)]
    picture = tkinter.PhotoImage(width=S.COLS * S.CELL, height=S.ROWS * S.CELL)
    picture.put(" ".join("{%s}" % row for row in rows for _ in range(S.CELL)))
    pictures.append(picture)
shown = canvas.create_image(0, 0, anchor="nw", state="hidden")


def step(n):
    if n < len(pictures) * 3:
        canvas.itemconfigure(shown, image=pictures[n % len(pictures)], state="normal")
        root.after(120, step, n + 1)
    else:
        canvas.itemconfigure(shown, state="hidden")




def wait():  # the test says when
    if os.path.exists("dist/go"):
        step(0)
    else:
        root.after(50, wait)


wait()
root.after(60000, root.destroy)
root.mainloop()
