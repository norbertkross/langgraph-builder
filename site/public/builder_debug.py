"""Sequential debug adapter for LangGraph Builder. Python 3.10+, standard library."""
import json
import os
import time
import uuid
from urllib.error import HTTPError
from urllib.request import Request, urlopen


class DebugRun:
    """Use one instance per workflow invocation. Wrap all effects in step()."""

    def __init__(self, service):
        self.service = service
        self.trace = str(uuid.uuid4())
        self.index = 0
        self.replay = os.getenv("BUILDER_REPLAY") or None
        self.url = os.environ["BUILDER_URL"]
        self.token = os.environ["BUILDER_TOKEN"]

    def _post(self, action, **fields):
        payload = {"trace": self.trace, "index": self.index, **fields}
        request = Request(
            self.url + "/debug/" + action,
            data=json.dumps(payload, allow_nan=False).encode(),
            headers={"Content-Type": "application/json", "X-Builder-Token": self.token},
        )
        try:
            with urlopen(request, timeout=10) as result:
                return json.load(result)
        except HTTPError as exc:
            raise RuntimeError(f"Builder rejected {action}: {exc.read().decode()}") from exc

    def step(self, name, state, execute, *, pause=False):
        self.index += 1
        reply = self._post("before", name=name, service=self.service, state=state,
                           replay=self.replay, pause=pause)
        while reply["status"] == "paused":
            time.sleep(0.3)
            reply = self._post("poll")
        if reply["status"] == "reused":
            return reply["output"]
        if reply["status"] != "running":
            raise RuntimeError(f"Unexpected checkpoint status: {reply['status']}")
        try:
            result = execute(reply["state"])
            json.dumps(result, allow_nan=False)
        except Exception as error:
            self._post("finish", error=type(error).__name__)
            raise
        self._post("finish", output=result)
        return result


if __name__ == "__main__":
    run = DebugRun("order-review")
    price = run.step("Lookup price", {"sku": "A"}, lambda state: 20)
    total = run.step("Compute total", {"price": price, "quantity": 2},
                     lambda state: state["price"] * state["quantity"], pause=True)
    print(run.step("Review", {"total": total}, lambda state: state["total"]))
