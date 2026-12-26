# Connect a running project to LangGraph Builder

Open **Projects → Monitor → Copy connection** and paste the shell exports in the terminal that starts your project. The receiver binds to loopback, normally on port 4318. Use the displayed address and the new session token each time Builder restarts. Keep the token out of source control and chat. The receiver stays available while Builder is open.

## Observe any instrumented stack

Use an OpenTelemetry SDK or Collector with an OTLP/HTTP trace exporter. Copy connection sets the traces endpoint, headers and protocol. Configure your exporter to honor them, set a service name, instrument the operations you want to inspect, and restart your service. Propagate trace context between services. Flush short-lived exporters before exiting.

Builder accepts HTTP POST /v1/traces with x-builder-token, application/x-protobuf or application/json, optional gzip, up to 4 MiB expanded. Use HTTP, not gRPC. A Collector on another host needs a securely forwarded connection. Builder stores spans in monitor.sqlite3 and groups by trace ID. A completed span appears when exported. Use Play recording, Back and Next to review recorded steps in start order without invoking any tools.

## Pause and replay existing code

Use site/public/builder_debug.py (Python 3.10+) or site/public/builder_debug.mjs (Node 20+). From the repository root, run either example in your connected terminal:

    python3 site/public/builder_debug.py
    node site/public/builder_debug.mjs

Select the paused trace and Compute total. Set quantity to 3. Choose Step over to pause again at Review. Continue to print 60. Set a breakpoint on Lookup price to pause there on future runs of this service. Use Clear breakpoint to remove it.

To fork a run, select an adapter step, click Copy replay command, paste it into the connected shell, and rerun the same program with the same entry inputs. The adapter reuses earlier recorded JSON outputs, then pauses with the selected step's saved input. Edit it and continue. The original trace remains available. Run `unset BUILDER_REPLAY` before a normal run.

Wrap your existing operations one at a time with DebugRun.step. Each callback receives the state from Builder. Use one DebugRun per sequential invocation. Wrap every external effect, including model and tool calls, that should be skipped during replay. Code outside the callbacks runs again. From the selected step onward, real effects can repeat. Use a test workspace and idempotent operations. A changed service name or step sequence before the target stops replay. Python's built-in adapter is synchronous. Use the protocol below for asynchronous integrations.

## Adapter protocol for other languages

Send JSON POST requests to BUILDER_URL with x-builder-token set to BUILDER_TOKEN. A trace is a fresh UUID. Use 1-based consecutive step numbers. Keep each request under 128 KiB. Use JSON-compatible inputs and results.

1. Before each operation POST /debug/before with {"trace":"<uuid>","index":1,"service":"shop","name":"Lookup","state":{"sku":"A"},"pause":false}. To replay, send the same optional "replay":"<original-uuid>:<target-index>" on every step in a new trace.
2. If status is paused, poll POST /debug/poll with {"trace":"<uuid>","index":1} every 300 ms. Keep waiting while paused. Never execute on an error or an unexpected status.
3. For reused, return the response's output directly and skip the operation. For running, validate the returned state against your application's schema, then invoke the original operation once with that state.
4. POST /debug/finish with {"trace":"<uuid>","index":1,"output":<JSON result>} or an "error" string instead of output. On failure stop the run. Do not repeat an external action to retry a lost response.

Only send selected nonsecret fields. Common sensitive OTLP attribute keys are masked, but checkpoint data, model content, free text and outputs can persist verbatim. The local database persists across restarts. Live processes must stay connected during pauses. Builder does not restore process memory or roll back changes in external systems.
