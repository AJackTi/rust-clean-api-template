// cargo-generate post hook: rename the template placeholders to the chosen
// project name by calling scripts/fill-template.sh.
//
// cargo-generate asks for confirmation before running the command unless the
// user passes `--allow-commands` (or `--silent --allow-commands`).
let project_name = to_kebab_case(variable::get("project-name"));
print(`Renaming template for ${project_name} ...`);
system::command("bash", ["scripts/fill-template.sh", project_name, "--no-test"]);
