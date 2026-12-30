import logging
async def shadowed(): return 5
def level(): return logging.getLevelName(10)
