"""Build a truth table from the reviewed ok-nte methods without importing ok-script."""
import ast
import hashlib
import itertools
from pathlib import Path
import sys
from types import SimpleNamespace

src=(Path(sys.argv[1])/"src/tasks/BaseStaminaTask.py").read_bytes()
if hashlib.sha256(src).hexdigest()!="f7c80fe20d2e17505be1ab78f879a5dfdec3e501fe28868dd05eb5b6aa68c86c":
    sys.exit("Unknown upstream revision. Review BaseStaminaTask before changing the pin.")
tree=ast.parse(src)
cls,=[c for c in tree.body if isinstance(c,ast.ClassDef) and c.name=="BaseStaminaTask"]
cls.bases=[]
cls.body=[node for node in cls.body if
          (isinstance(node,ast.FunctionDef) and node.name in
           ("daily_activity_complete","calculate_remaining_stamina")) or
          (isinstance(node,ast.Assign) and getattr(node.targets[0],"id","") in
           ("DAILY_ACTIVITY_REQUIREMENT","DAILY_STAMINA_REQUIREMENT"))]
tree.body=[cls]
ns={"DailyActivity":SimpleNamespace}
exec(compile(tree,"BaseStaminaTask.py","exec"),ns)
ref=ns["BaseStaminaTask"].calculate_remaining_stamina
for score,spent,target in itertools.product([None,0,20,99,100,120],[None,0,60,179,180,220],[0,40,180,240]):
    try:
        result=ref(SimpleNamespace(daily_activity=score,used_stamina=spent),target)
    except ValueError:
        result=None
    print(score,spent,target,result)
