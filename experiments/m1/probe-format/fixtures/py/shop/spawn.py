import multiprocessing
def one(x): return x
def charge():
    with open("charges", "a") as f: f.write("x")
    with multiprocessing.get_context("spawn").Pool(1) as p: return p.map(one, [5])[0]
