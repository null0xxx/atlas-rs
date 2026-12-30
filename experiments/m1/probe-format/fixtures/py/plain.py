# What an ordinary caller sees
from shop.env import seen
r = seen()
import json
print(json.dumps(r))
