// Sequential debug adapter for Node.js 20+. Use one instance per invocation.
import { randomUUID } from "node:crypto";
import { setTimeout as sleep } from "node:timers/promises";
import { pathToFileURL } from "node:url";

export class DebugRun {
  constructor(service) {
    this.service = service;
    this.trace = randomUUID();
    this.index = 0;
    this.replay = process.env.BUILDER_REPLAY || null;
    this.url = process.env.BUILDER_URL;
    this.token = process.env.BUILDER_TOKEN;
    if (!this.url || !this.token)
      throw new Error("Copy connection from Builder first.");
  }

  async post(action, fields = {}) {
    const result = await fetch(this.url + "/debug/" + action, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "x-builder-token": this.token,
      },
      body: JSON.stringify({ trace: this.trace, index: this.index, ...fields }),
      signal: AbortSignal.timeout(10000),
      redirect: "error",
    });
    if (!result.ok)
      throw new Error(
        "Builder rejected " + action + ": " + (await result.text()),
      );
    return result.json();
  }

  async step(name, state, execute, { pause = false } = {}) {
    this.index++;
    let reply = await this.post("before", {
      service: this.service,
      name,
      state,
      replay: this.replay,
      pause,
    });
    while (reply.status === "paused") {
      await sleep(300);
      reply = await this.post("poll");
    }
    if (reply.status === "reused") return reply.output;
    if (reply.status !== "running")
      throw new Error("Unexpected checkpoint status: " + reply.status);
    let output;
    try {
      output = await execute(reply.state);
      if (JSON.stringify(output) === undefined)
        throw new Error("Return JSON from each step.");
    } catch (error) {
      await this.post("finish", { error: error?.name || "Error" });
      throw error;
    }
    await this.post("finish", { output });
    return output;
  }
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  const run = new DebugRun("order-review");
  const price = await run.step("Lookup price", { sku: "A" }, () => 20);
  const total = await run.step(
    "Compute total",
    { price, quantity: 2 },
    (state) => state.price * state.quantity,
    { pause: true },
  );
  console.log(await run.step("Review", { total }, (state) => state.total));
}
