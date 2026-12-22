"""Run the reviewed normalize_items method without importing ok-script."""
import ast
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from types import SimpleNamespace
import sys

src=(Path(sys.argv[1])/'src/tasks/daily/DailyRoutineTask.py').read_bytes()
if sha256(src).hexdigest()!='87b1c752df388eef2d2957df97cdbc1d04a46e8785503a8fffb8469dff810292':
    sys.exit("Review the changed routine before updating the source pin")
tree=ast.parse(src)
fn,=[n for n in ast.walk(tree) if isinstance(n,ast.FunctionDef) and n.name=='normalize_items']
entries,=[n.value for n in tree.body if isinstance(n,ast.Assign) and getattr(n.targets[0],"id",None)=="DAILY_ROUTINE_ENTRIES"]
ns={'deepcopy':deepcopy}
exec(compile(ast.Module(body=[fn],type_ignores=[]),"DailyRoutineTask.py","exec"),ns)
registry={}
for entry in entries.elts:
    key=entry.args[0]
    if isinstance(key,ast.Name):
        key,=[n.value for n in tree.body if isinstance(n,ast.Assign) and getattr(n.targets[0],"id",None)==key.id]
    registry[ast.literal_eval(key)]=SimpleNamespace(
        enabled_by_default=len(entry.args)>2 and ast.literal_eval(entry.args[2]),
        exclusive_group=ast.literal_eval(entry.args[3]) if len(entry.args)>3 else None)
def encode(items):
    return ' '.join(str((1+list(registry).index(i["id"]))*(1 if i["enabled"] else -1)) for i in items)
for num in range(1<<len(registry)):
    rows=[dict(id=k,enabled=bool(num&(1<<i))) for i,k in enumerate(registry)]
    for saved in [rows,rows[::-2]+rows[-1:]]:
        task=SimpleNamespace(config={"items":saved},CONF_ITEMS="items",entries_by_id=lambda:registry)
        print(encode(saved)+'|'+encode(ns["normalize_items"](task,prune_missing=True)))
