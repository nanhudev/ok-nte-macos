"""Evaluate only the pinned FishingTask discrete controller with a fake key sink."""
import ast
import hashlib
import itertools
from pathlib import Path
import sys
from types import SimpleNamespace

src=(Path(sys.argv[1])/"src/tasks/onetime/FishingTask.py").read_bytes()
if hashlib.sha256(src).hexdigest()!="47fdbae885817d675596304774f975152ca915b70efb744ac740dc195e91af5f":
    sys.exit("Review the changed upstream FishingTask before updating the source pin.")
tree=ast.parse(src)
cls,=[node for node in tree.body if isinstance(node,ast.ClassDef) and node.name=="FishingTask"]
methods=[fn for fn in cls.body if isinstance(fn,ast.FunctionDef) and fn.name in ("_bar_metrics","apply_bar_control_discrete")]
assert len(methods)==2
ns={}
exec(compile(ast.Module(body=methods,type_ignores=[]),"FishingTask.py","exec"),ns)
for width,delta,last in itertools.product((24,41,50,100,125,260),range(-150,151),(-1,0,2)):
    keys={-1:None,0:"a",2:"d"}
    sent=[]
    task=SimpleNamespace(_last_direction=keys[last],config={},CONF_TAP_MULTIPLIER="multiplier",
        send_key=lambda key,down_time:sent.append((key,down_time)),log_debug_gated=lambda *a,**kw:None)
    task._bar_metrics=lambda state:ns["_bar_metrics"](task,state)
    ns["apply_bar_control_discrete"](task,dict(pointer_center=220+delta,pointer_width=3,zone_center=220,zone_width=width))
    key,hold=sent[0] if sent else (None,0)
    print(width,delta,last,{k:i for i,k in keys.items()}[key],int(hold*1000+0.5))
