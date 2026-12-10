"""Capture paired-frontend replies in the order consumed by the shared egui review test."""
from time import monotonic, sleep


def capture_reviews(folder, submit, cli, finished):
    drafts = []
    for name in ("first-course", "second-course"):
        source = folder / f"{name}.udk"
        source.write_bytes(name.encode() * 512)
        staged = finished(submit("stage_import", {"path": str(source)})["Ok"])
        drafts.append(staged)

    exchanges = []
    first, second = drafts
    for operation, changed, selected in (("apply_import", first, second), ("discard_draft", second, first)):
        args = {"id": changed["draft_id"], "revision": changed["revision"]}
        receipt = submit(operation, args)["Ok"]
        # Open the other review before collecting this accepted job's terminal reply.
        visible = submit("inspect_draft", {"id": selected["draft_id"]})["Ok"]
        result = finished(receipt)
        job = submit("get_job", {"id": receipt["job_id"]})["Ok"]
        assert job["state"] == "succeeded" and job["result"] == result
        assert visible["id"] != args["id"] and visible["applied"] == (operation == "discard_draft")
        assert submit("inspect_draft", {"id": visible["id"]})["Ok"] == visible
        exchanges.append({"selected": visible, "command": {"operation": operation, **args},
                          "job_id": job["id"], "result": {"Ok": result}})
    print("PASS paired API inspected another draft before collecting the original apply and discard results")
    return {"interleaved": exchanges, "destination": changed_destination(folder, submit, cli, finished)}


def changed_destination(folder, submit, cli, finished):
    path = folder / "shared-course.udk"
    path.write_bytes(b"same file for both imports")
    source = {"path": str(path)}
    first = finished(cli("stage_import", source))
    second = finished(submit("stage_import", source)["Ok"])

    first = finished(cli("edit_import", {"id": first["draft_id"], "revision": first["revision"],
                                         "main_file": path.name, "name": "Published course", "author": "Map club"}))
    existing = finished(cli("apply_import", {"id": first["draft_id"], "revision": first["revision"]}))
    args = {"id": second["draft_id"], "revision": second["revision"]}
    rejected = submit("apply_import", args)["Ok"]
    deadline = monotonic() + 10
    while True:
        job = submit("get_job", {"id": rejected["job_id"]})["Ok"]
        if job["state"] == "failed":
            break
        assert job["state"] in ("queued", "running") and monotonic() < deadline, job
        sleep(0.03)
    assert job["error"]["code"] == "conflict"
    lookup = {"id": args["id"]}
    stale = submit("inspect_draft", lookup)["Ok"]
    assert stale == cli("inspect_draft", lookup) and stale["destination_changed"]
    unchanged = {**args, **{key: stale[key] for key in ("main_file", "name", "author")}}
    finished(submit("edit_import", unchanged)["Ok"])
    fresh = submit("inspect_draft", lookup)["Ok"]
    assert fresh["revision"] == stale["revision"] + 1 and not fresh["destination_changed"]
    assert fresh["name"] == stale["name"] and fresh["existing_map"]["name"] == "Published course"
    def cached_names():
        return [m["name"] for m in cli("snapshot")["maps"] if m["id"] == existing["map_id"]]
    assert cached_names() == ["Published course"]
    published = finished(submit("apply_import", {**lookup, "revision": fresh["revision"]})["Ok"])
    assert published["map_id"] == existing["map_id"] and cached_names() == [fresh["name"]]
    print("PASS the paired frontend refreshed a changed destination with unchanged draft fields, reviewed the existing title and published once")
    return {"stale": stale, "refreshed": fresh, "error": job["error"], "published": published}
