#!/usr/bin/env python3
"""try.py ENGINE: the whole way with a real Home Assistant on http://localhost:8123, as the app
goes it: sign in with name and password, open the line, ask for everything, switch a lamp."""
import json, subprocess, sys, threading, time, urllib.parse, urllib.request
U = "http://localhost:8123"; ME = U + "/"
def call(path, body=None, form=None, token=None):
    d = urllib.parse.urlencode(form).encode() if form else json.dumps(body).encode() if body is not None else None
    r = urllib.request.Request(U + path, d, {"Content-Type": "application/x-www-form-urlencoded" if form else "application/json"})
    if token: r.add_header("Authorization", "Bearer " + token)
    return json.loads(urllib.request.urlopen(r, timeout=30).read() or b"null")
for _ in range(150):
    try: call("/api/onboarding"); break
    except Exception: time.sleep(1)
call("/api/onboarding/users", dict(client_id=ME, name="Ada", username="ada", password="prova-1234", language="en"))  # (a home that lives for a minute)
f = call("/auth/login_flow", dict(client_id=ME, handler=["homeassistant", None], redirect_uri=ME)); print("flow", f["type"], [x["name"] for x in f["data_schema"]])
bad = call("/auth/login_flow/" + f["flow_id"], dict(client_id=ME, username="ada", password="wrong")); print("wrong password:", bad["type"], bad["errors"])
ok = call("/auth/login_flow/" + f["flow_id"], dict(client_id=ME, username="ada", password="prova-1234")); print("right one:", ok["type"])
t = call("/auth/token", form=dict(grant_type="authorization_code", code=ok["result"], client_id=ME)); print("token", sorted(t))
t2 = call("/auth/token", form=dict(grant_type="refresh_token", refresh_token=t["refresh_token"], client_id=ME)); print("renewed", sorted(t2))
p = subprocess.Popen([sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1); got = []
threading.Thread(target=lambda: [got.append(json.loads(l)) for l in p.stdout], daemon=True).start()
def put(m): p.stdin.write(json.dumps(m) + "\n"); p.stdin.flush()
def wait(f, what):
    end = time.time() + 20
    while time.time() < end:
        for m in got:
            if f(m): return m
        time.sleep(.05)
    raise SystemExit(f"no {what}; heard {[str(m)[:120] for m in got]}")
put({"url": U}); wait(lambda m: m.get("line") == "open", "line"); wait(lambda m: m.get("type") == "auth_required", "question")
put({"type": "auth", "access_token": t2["access_token"]}); wait(lambda m: m.get("type") == "auth_ok", "welcome")
def ask(n, **m): put(dict(id=n, **m)); r = wait(lambda x: x.get("id") == n and x.get("type") == "result", f"answer {n}"); assert r["success"], r; return r["result"]
print("states", len(ask(1, type="get_states"))); print("areas", ask(2, type="config/area_registry/list")); print("devices", len(ask(3, type="config/device_registry/list"))); print("entities", len(ask(4, type="config/entity_registry/list")))
print("services", len(ask(5, type="get_services"))); ask(6, type="subscribe_entities")
first = wait(lambda m: m.get("id") == 6 and m.get("type") == "event", "first look")["event"]; print("looks", len(first["a"]))
lamps = [k for k in first["a"] if k.startswith(("light.", "switch.", "input_boolean."))]; print(lamps)
l = lamps[0]; was = first["a"][l]["s"]; ask(7, type="call_service", domain="homeassistant", service="toggle", service_data={}, target={"entity_id": l})
c = wait(lambda m: m.get("id") == 6 and l in m.get("event", {}).get("c", {}) and "s" in m["event"]["c"][l].get("+", {}), "change")["event"]["c"][l]["+"]["s"]; print(l, was, "->", c); assert c != was
p.stdin.close(); assert p.wait(10) == 0; print("all well")
