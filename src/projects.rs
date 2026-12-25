// Core functions

use crate::utils::*;
use std::{
    collections::HashMap,
    env::var,
    fs::{copy, exists, remove_dir_all},
    path::Path,
    process::exit,
};

// Project name
pub fn prj_name() -> ProjectResult<ProjectInfo> {
    // Check psp log for update
    let log_step = "prj_name";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            let values: Vec<&str> = v.split(" ").collect();
            if exists(values[0])? {
                return Ok((values[0].to_string(), values[1].to_string(), 0));
            }
        }
    }
    // Check environment variable
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let folder_separator = "/";
    #[cfg(target_os = "windows")]
    let folder_separator = "\\";
    let psp_config = read_psp_config()?;
    let env_name = var("PSP_NAME").ok();
    let env_profile = env_profile();
    let mut name = if let Some(env_name) = env_name {
        info(format!("project name: {env_name}"));
        env_name
    } else if !&psp_config.is_empty()
        && !psp_config.get("project").is_none()
        && !psp_config.get("project").unwrap().get("name").is_none()
    {
        let config_name = &psp_config["project"]["name"].as_str().unwrap();
        info(format!("project name: {config_name}"));
        config_name.to_string()
    } else {
        String::new()
    };
    // Check is path is empty
    while name.is_empty() {
        name = prompt_text("Name of Python project:", "None", "Type name or path")
            .trim()
            .trim_end_matches(folder_separator)
            .to_string();
        if name.is_empty() {
            warning("write a valid name or path".to_string());
        }
    }
    // Make package path parts
    let project_name = name.replace(" ", "_");
    let project = Path::new(&project_name);
    let package_name = Path::new(&project_name)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_lowercase();
    let package = project.join(&package_name);
    let root = Path::new(package.parent().unwrap());
    // Check if a project path already exists
    if project.exists() {
        let message = if exists(project.join("pyproject.toml"))? {
            let ret = format!(
                "Python project `{}` exists. Do you want continue?",
                root.display()
            );
            ret
        } else {
            let ret = format!("Path `{}` exists. Do you want continue?", root.display());
            ret
        };
        let help = if exists(project.join("pyproject.toml"))? {
            "Python project will upgrade"
        } else {
            "Some files will be overwritten"
        };
        let project_exists = prompt_confirm(message.as_str(), false, help);
        if !project_exists {
            info(format!("the path `{}` unchanged", root.display()));
            exit(0)
        }
    }
    let dir_ret = make_dirs(format!("{}", root.display()).as_str());
    if let Err(e) = dir_ret {
        error(format!("{e}"));
    }
    // Check the version of a Python project
    let pyver = env_pyversion();
    let content = format!("__version__ = \"{pyver}\"\n");
    if !create_from_profile(
        env_profile.clone(),
        &package,
        package_name.to_string(),
        &content,
    ) {
        exit(1);
    }
    let values = (
        root.to_string_lossy().to_string(),
        package.file_name().unwrap().to_string_lossy().to_string(),
        0,
    );
    // Write psp log
    write_log(
        LOGFILE,
        format!("{}: {} {}", log_step, values.0, values.1).as_str(),
    );
    Ok(values)
}

// Project git
pub fn prj_git(name: &str, shortcut: &String) -> ProjectResult<GitStatus> {
    // Check psp log for update
    let mut exit_status: ExitStatus = 0;
    let log_step = "prj_git";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            return Ok((v.parse::<bool>()?, exit_status));
        }
    }
    // Check environment variable
    let psp_config = read_psp_config()?;
    let env_git = var("PSP_GIT").unwrap_or("false".to_string()).parse().ok();
    let mut ret = false;
    let confirm = if let Some(true) = env_git {
        info(format!("git enable: {}", env_git.unwrap().to_string()));
        true
    } else if !&psp_config.is_empty()
        && !psp_config.get("git").is_none()
        && !psp_config.get("git").unwrap().get("enabled").is_none()
    {
        let config_git = &psp_config["git"].get("enabled").unwrap().as_bool().unwrap();
        info(format!("git enable: {config_git}"));
        config_git.to_owned()
    } else if shortcut == "quick" || shortcut == "full" {
        true
    } else if shortcut == "simple" {
        false
    } else {
        prompt_confirm("Do you want to start git repository?", true, "None")
    };
    if confirm {
        let mut git = make_command("git", name, name, vec!["init".to_string()], false);
        let output = git.output().expect("git should be installed");
        // Check if the command exits successfully
        if !output.status.success() {
            exit_status = 2;
            error("something wrong with `git init`".to_string());
            return Ok((false, exit_status));
        }
        // Create a data map with variables
        let mut data = HashMap::new();
        data.insert("SIGNATURE", SIGNATURE);
        data.insert("VERSION", VERSION);
        let gitignore_template = Path::new(name).join(".gitignore").display().to_string();
        let file_ret = render_template("gitignore.hbs", &gitignore_template, data, false);
        ret = if file_ret {
            true
        } else {
            error("`.gitignore` creation failed".to_string());
            exit_status = 2;
            false
        };
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, ret).as_str());
    Ok((ret, exit_status))
}

// Project unit tests
pub fn prj_test(root: &str, name: &str, shortcut: &String) -> ProjectResult<TestStatus> {
    // Check psp log for update
    let ret: bool;
    let mut exit_status: ExitStatus = 0;
    let log_step = "prj_test";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            return Ok((v.parse::<bool>()?, 0));
        }
    }
    // Check environment variable
    let psp_config = read_psp_config()?;
    let env_test = var("PSP_TEST").unwrap_or("false".to_string()).parse().ok();
    let confirm = if let Some(true) = env_test {
        info(format!("tests enable: {}", env_test.unwrap().to_string()));
        true
    } else if !&psp_config.is_empty()
        && !psp_config.get("tests").is_none()
        && !psp_config.get("tests").unwrap().get("enabled").is_none()
    {
        let config_tests = &psp_config["tests"]
            .get("enabled")
            .unwrap()
            .as_bool()
            .unwrap();
        info(format!("tests enable: {config_tests}"));
        config_tests.to_owned()
    } else if !is_none(shortcut) {
        true
    } else {
        prompt_confirm("Do you want unit test files?", true, "None")
    };
    if confirm {
        // Make directories structure
        let tests_dir = Path::new(root).join("tests");
        let tests_path = tests_dir.display();
        if !create_python_package(tests_dir.as_path(), "") {
            error(format!("tests package {tests_path} creation failed."));
            exit_status = 5;
        }
        let project_name = name.to_lowercase();
        let project_version = env_pyversion();
        let data = HashMap::from([
            ("SIGNATURE", SIGNATURE),
            ("VERSION", VERSION),
            ("PRJ_NAME", &project_name),
            ("PRJ_VER", &project_version),
        ]);
        let test_module = tests_dir.join(format!("test_{project_name}.py"));
        let file_ret = render_template(
            "test_module.hbs",
            test_module.to_str().unwrap(),
            data,
            false,
        );
        if !file_ret {
            error(format!("`test_{project_name}.py` render failed"));
            exit_status = 5;
        }
        ret = true;
    } else {
        ret = false;
        exit_status = 5;
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, ret).as_str());
    Ok((ret, exit_status))
}

// Project venv
pub fn prj_venv(name: &str, shortcut: &String) -> ProjectResult<VirtualEnvStatus> {
    // Check psp log for update
    let mut ret: bool;
    let mut exit_status: ExitStatus = 0;
    let log_step = "prj_venv";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            return Ok((v.parse::<bool>()?, 0));
        }
    }
    // Check environment variable
    let psp_config = read_psp_config()?;
    let env_venv = var("PSP_VENV").unwrap_or("false".to_string()).parse().ok();
    let confirm = if let Some(true) = env_venv {
        info(format!(
            "virtual environment enable: {}",
            env_venv.unwrap().to_string()
        ));
        true
    } else if !&psp_config.is_empty()
        && !psp_config.get("project").is_none()
        && !psp_config
            .get("project")
            .unwrap()
            .get("virtualenv")
            .is_none()
    {
        let config_venv = &psp_config["project"]
            .get("virtualenv")
            .unwrap()
            .as_bool()
            .unwrap();
        info(format!("virtual environment enable: {config_venv}"));
        config_venv.to_owned()
    } else if shortcut == "quick" || shortcut == "full" {
        true
    } else if shortcut == "simple" {
        false
    } else {
        prompt_confirm("Do you want to create a virtual environment?", true, "None")
    };
    ret = false;
    if confirm {
        let mut python = make_command(
            PYTHON_BIN,
            name,
            name,
            vec!["-m".to_string(), "venv".to_string(), ".venv".to_string()],
            false,
        );
        let output = python
            .output()
            .expect(format!("{PYTHON_BIN} should be installed").as_str());
        // Check if the command exits successfully
        if !output.status.success() {
            error("`.venv` creation failed".to_string());
            exit_status = 3;
        } else {
            ret = true;
        }
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, ret).as_str());
    Ok((ret, exit_status))
}

// Project dependencies
pub fn prj_deps(name: &str, venv: bool, shortcut: &String) -> ProjectResult<DependenciesStatus> {
    // Check psp log for update
    let mut exit_status: ExitStatus = 0;
    let log_step = "prj_deps";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            let values: Vec<&str> = v.split(" ").collect();
            if !is_none(values[0]) {
                return Ok((values.iter().map(|s| s.to_string()).collect(), 0));
            }
        }
    }
    // Check environment variables
    let psp_config = read_psp_config()?;
    let env_common_deps = if !&psp_config.is_empty()
        && !psp_config.get("dependencies").is_none()
        && !psp_config
            .get("dependencies")
            .unwrap()
            .get("common")
            .is_none()
    {
        let config_common_deps = &psp_config["dependencies"]
            .get("common")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect::<Vec<String>>()
            .join(" ");
        Some(config_common_deps.to_owned())
    } else {
        var("PSP_COMMON_DEPS").ok()
    };
    let env_deps = var("PSP_DEPS").ok();
    let env_pm = if !&psp_config.is_empty()
        && !psp_config.get("dependencies").is_none()
        && !psp_config
            .get("dependencies")
            .unwrap()
            .get("manager")
            .is_none()
    {
        Some(
            psp_config["dependencies"]["manager"]
                .as_str()
                .unwrap()
                .to_string(),
        )
    } else {
        var("PSP_PACKAGE_MANAGER").ok()
    };
    let deps = if let Some(env_deps) = env_deps {
        info(format!("dependencies: {env_deps}"));
        env_deps
    } else if !&psp_config.is_empty()
        && !psp_config.get("dependencies").is_none()
        && !psp_config
            .get("dependencies")
            .unwrap()
            .get("project")
            .is_none()
    {
        let config_deps = &psp_config["dependencies"]
            .get("project")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect::<Vec<String>>()
            .join(" ");
        info(format!("dependencies: {config_deps}"));
        config_deps.to_owned()
    } else if shortcut == "simple" || shortcut == "quick" {
        "No".to_string()
    } else {
        prompt_text(
            "Install dependencies:",
            "No",
            "Write package(s) separates with spaces or empty",
        )
    };
    // Check if there are common dependencies
    let common_dependencies = if let Some(env_common_deps) = env_common_deps {
        info(format!("common dependencies: {env_common_deps}"));
        env_common_deps
            .as_str()
            .split_whitespace()
            .map(|s| s.to_string())
            .collect::<Vec<String>>()
    } else {
        vec![]
    };
    // Split String into Vector
    let mut dependencies: Vec<String> = if !is_none(&deps) {
        deps.as_str()
            .split_whitespace()
            .map(|s| s.to_string())
            .collect()
    } else {
        vec![]
    };
    // Extend dependencies
    if !common_dependencies.is_empty() {
        dependencies.extend(common_dependencies);
    }
    if !dependencies.is_empty() {
        let bin = if let Some(env_pm) = &env_pm {
            env_pm.as_str()
        } else {
            PIP_BIN
        };
        let mut pm = make_pm(bin, name, name, dependencies.clone(), venv);
        let output = pm
            .output()
            .expect(format!("{bin} should be installed").as_str());
        // Check if the command exits successfully
        if !output.status.success() {
            error(format!("dependencies ({deps}) installation failed"));
            exit_status = 6;
        }
        // Build a requirements.txt file
        let content = format!(
            "# {SIGNATURE}, version {VERSION}\n\n{}",
            dependencies.join("\n")
        );
        let requirements_file = Path::new(name);
        let requirements = make_file(
            requirements_file
                .join("requirements.txt")
                .display()
                .to_string()
                .as_str(),
            content,
        );
        if let Err(e) = requirements {
            error(format!("{e}"));
            exit_status = 6;
        }
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, deps).as_str());
    Ok((dependencies, exit_status))
}

// Project pyproject.toml
pub fn prj_toml(
    root: &str,
    name: &str,
    deps: &Vec<String>,
    git_info: GitInfo,
    license: String,
    tests: bool,
    docs: &str,
    tox: bool,
    venv: bool,
) -> ProjectResult<ProjectConfStatus> {
    let mut exit_status: ExitStatus = 0;
    // Check git information
    let mut documentation = "https://docs.python.org/3/".to_string();
    let mut repository = "https://github.com/python".to_string();
    let mut changelog = "https://docs.python.org/3/whatsnew/changelog.html".to_string();
    // Check the homepage of a Python project
    let env_pyhomepage = var("PSP_PYHOMEPAGE").ok();
    let pyhomepage = if let Some(homepage) = env_pyhomepage {
        homepage
    } else {
        "https://python.org/".to_string()
    };
    let env_profile = env_profile();
    // Check description of a Python project
    let env_pydescription = var("PSP_PYDESC").ok();
    let pydescription = if let Some(description) = env_pydescription {
        description
    } else {
        format!("{} Python package", name.to_lowercase())
    };
    let description = pydescription;
    let (mut username, mut email) = env_pyauthor();
    let mut homepage = pyhomepage;
    if !is_none(git_info.0.as_str()) && !is_none(git_info.1.as_str()) {
        let git_repo = &git_info.0.to_lowercase();
        let git_user = &git_info.1.to_lowercase();
        repository = format!(
            "https://{}.com/{}/{}",
            git_repo,
            git_user,
            name.to_lowercase()
        );
        changelog = format!("{}/blob/main/CHANGES.md", &repository);
        if email == "psp@python.com" {
            username = format!("{}", git_user);
            email = format!("{}@{}.com", git_user, git_repo);
        }
        if homepage == "https://python.org/" {
            homepage = format!("https://{}.org/", name.to_lowercase());
        }
        documentation = format!("{}/docs", repository);
    }
    let classifiers = vec!["Programming Language :: Python :: 3"];
    // Check dependencies
    let requirements = if deps.contains(&"No".to_string()) {
        "[]".to_string()
    } else {
        format!("{deps:?}")
    };
    // Create a data map with variables
    let builder = make_builder(root, venv);
    let project_name = name.to_lowercase();
    let project_version = env_pyversion();
    let python_version = get_python_version();
    let stringed_classifiers = format!("{:?}", classifiers);
    let module = if env_profile == "module" { "true" } else { "" };
    let package_data = if env_profile == "website" { "true" } else { "" };
    let modules = format!("[\"{project_name}\"]");
    let package_data_list = vec!["templates/*", "static/*", "templates/**/*", "static/**/*"];
    let stringed_package_data_list = format!("{project_name} = {package_data_list:?}");
    let mut dev_dependencies: Vec<&str> = vec![];
    let mut stringed_dev_dependencies = format!("{:?}", dev_dependencies);
    let mut data = HashMap::from([
        ("SIGNATURE", SIGNATURE),
        ("VERSION", VERSION),
        ("BUILDER", &builder),
        ("MODULE", &module),
        ("MODULES", &modules),
        ("PACKAGE_DATA", &package_data),
        ("PACKAGE_DATA_LIST", &stringed_package_data_list),
        ("PRJ_NAME", &project_name),
        ("PRJ_VER", &project_version),
        ("USERNAME", &username),
        ("EMAIL", &email),
        ("DESCRIPTION", &description),
        ("PYTHON", &python_version),
        ("CLASSIFIERS", &stringed_classifiers),
        ("DEPS", &requirements),
        ("HOMEPAGE", &homepage),
        ("DOCUMENTATION", &documentation),
        ("REPOSITORY", &repository),
        ("CHANGELOG", &changelog),
    ]);
    // Check if license is set
    if !is_none(license.as_str()) {
        data.insert("LICENSE", "true");
    }
    // Check if tests is set
    if tests {
        dev_dependencies.push("pytest");
    }
    // Check if docs is set
    if !is_none(docs) {
        dev_dependencies.push(docs);
    }
    // Check if tox is set
    if tox {
        dev_dependencies.push("tox");
    }
    // Check if dev dependencies is present
    if !dev_dependencies.is_empty() {
        stringed_dev_dependencies = format!("{:?}", dev_dependencies);
        data.insert("OTHER_DEPS", "true");
        data.insert("DEV_DEPS", &stringed_dev_dependencies);
    }
    let pyproject_path = Path::new(root).join("pyproject.toml");
    let pyproject_template = pyproject_path.display().to_string();
    // Check if pyproject.toml exists
    if exists(&pyproject_path)? {
        let mut pyproject = read_toml(&pyproject_path)?;
        // Update dependencies
        if !pyproject["project"]["dependencies"].is_none() {
            let pyproject_deps = pyproject["project"]["dependencies"].as_array_mut().unwrap();
            let mut extended_deps = deps.clone();
            extended_deps.extend(
                pyproject_deps
                    .iter()
                    .map(|v| v.as_str().unwrap().to_string()),
            );
            extended_deps.sort();
            extended_deps.dedup();
            pyproject_deps.clear();
            pyproject_deps.extend(extended_deps);
        }
        // Update dev dependencies
        if !pyproject["project"]["optional-dependencies"]["dev"].is_none() {
            let pyproject_dev_deps = pyproject["project"]["optional-dependencies"]["dev"]
                .as_array_mut()
                .unwrap();
            let mut extended_dev_deps = dev_dependencies
                .clone()
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<String>>();
            extended_dev_deps.extend(
                pyproject_dev_deps
                    .iter()
                    .map(|v| v.as_str().unwrap().to_string()),
            );
            extended_dev_deps.sort();
            extended_dev_deps.dedup();
            pyproject_dev_deps.clear();
            pyproject_dev_deps.extend(extended_dev_deps);
        }
        // Update classifiers
        if !pyproject["project"]["classifiers"].is_none() {
            let pyproject_classifiers = pyproject["project"]["classifiers"].as_array_mut().unwrap();
            let mut extended_classifiers = classifiers
                .clone()
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<String>>();
            extended_classifiers.extend(
                pyproject_classifiers
                    .iter()
                    .map(|v| v.as_str().unwrap().to_string()),
            );
            extended_classifiers.sort();
            extended_classifiers.dedup();
            pyproject_classifiers.clear();
            pyproject_classifiers.extend(extended_classifiers);
        }
        // Update package data
        if pyproject.contains_table("tool.setuptools.package-data") {
            let pyproject_package_data = pyproject["tool"]["setuptools"]["package-data"]
                [&project_name]
                .as_array_mut()
                .unwrap();
            let mut extended_package_data = package_data_list
                .clone()
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<String>>();
            extended_package_data.extend(
                pyproject_package_data
                    .iter()
                    .map(|v| v.as_str().unwrap().to_string()),
            );
            extended_package_data.sort();
            extended_package_data.dedup();
            pyproject_package_data.clear();
            pyproject_package_data.extend(extended_package_data);
        }
        // Write pyproject
        if let Err(err) = write_toml(&pyproject_path, &pyproject) {
            error(format!("`pyproject.toml` update failed: {err}"));
            exit_status = 12;
        }
    } else {
        let file_ret = render_template("pyproject.hbs", &pyproject_template, data, false);
        if !file_ret {
            error("`pyproject.toml` render failed".to_string());
            exit_status = 12;
        }
    }
    Ok(((), exit_status))
}

// Project CI
pub fn prj_ci(name: &str, deps: &Vec<String>, shortcut: &String) -> ProjectResult<CIStatus> {
    let mut exit_status: ExitStatus = 0;
    // Check psp log for update
    let log_step = "prj_ci";
    if check_log(log_step, LOGFILE) {
        return Ok(((), exit_status));
    }
    let options = vec![
        "None",
        "CircleCI",
        "GitHub Actions",
        "GitLab CI/CD",
        "TravisCI",
    ];
    // Check environment variable
    let psp_config = read_psp_config()?;
    let env_ci = var("PSP_CI").ok();
    let ci = if let Some(env_ci) = env_ci {
        info(format!("remote CI provider: {env_ci}"));
        env_ci
    } else if !&psp_config.is_empty()
        && !psp_config.get("tests").is_none()
        && !psp_config
            .get("tests")
            .unwrap()
            .get("ci_provider")
            .is_none()
    {
        let config_ci = &psp_config["tests"]["ci_provider"].as_str().unwrap();
        info(format!("remote CI provider: {config_ci}"));
        config_ci.to_string()
    } else if shortcut == "simple" || shortcut == "quick" {
        "None".to_string()
    } else {
        prompt_select("Select remote CI provider:", options, "None")
    };
    let requirements = if deps.contains(&"No".to_string()) {
        "".to_string()
    } else {
        deps.join(" ")
    };
    let python_version = get_python_version();
    let package_name = Path::new(name).file_name().unwrap().to_str().unwrap();
    // Select Ci configurations
    if ci.as_str().to_lowercase() == "travisci" {
        // Create a data map with variables
        let data = HashMap::from([
            ("SIGNATURE", SIGNATURE),
            ("VERSION", VERSION),
            ("REQUIREMENTS", &requirements),
            ("PYTHON", &python_version),
        ]);
        let travis_template = Path::new(name).join(".travis.yml").display().to_string();
        let file_ret = render_template("travis.hbs", &travis_template, data, false);
        if !file_ret {
            error("`.travis.yml render failed".to_string());
            exit_status = 9;
        }
    } else if ci.as_str().to_lowercase() == "circleci" {
        let circleci_dir = Path::new(name).join(".circleci");
        let dir_ret = make_dirs(circleci_dir.display().to_string().as_str());
        if let Err(e) = dir_ret {
            error(format!("{e}"));
        }
        // Create a data map with variables
        let data = HashMap::from([
            ("SIGNATURE", SIGNATURE),
            ("VERSION", VERSION),
            ("REQUIREMENTS", &requirements),
        ]);
        let circleci_template = Path::new(circleci_dir.as_path())
            .join("config.yml")
            .display()
            .to_string();
        let file_ret = render_template("circleci.hbs", &circleci_template, data, false);
        if !file_ret {
            error("`.circleci/config.yml` render failed".to_string());
            exit_status = 9;
        }
    } else if ci.as_str().to_lowercase().replace(" ", "").replace("/", "") == "githubactions" {
        let github_dir = Path::new(name).join(".github").join("workflows");
        let dir_ret = make_dirs(github_dir.display().to_string().as_str());
        if let Err(e) = dir_ret {
            error(format!("{e}"));
        }
        // Create a data map with variables
        let data = HashMap::from([
            ("SIGNATURE", SIGNATURE),
            ("VERSION", VERSION),
            ("PYTHON", &python_version),
            ("PACKAGE", package_name),
        ]);
        let github_template = Path::new(github_dir.as_path())
            .join("python-app.yml")
            .display()
            .to_string();
        let file_ret = render_template("githubactions.hbs", &github_template, data, false);
        if !file_ret {
            error("`python-app.yml` render failed".to_string());
            exit_status = 9;
        }
    } else if ci.as_str().to_lowercase().replace(" ", "").replace("/", "") == "gitlabcicd" {
        // Create a data map with variables
        let data = HashMap::from([
            ("SIGNATURE", SIGNATURE),
            ("VERSION", VERSION),
            ("PYTHON", &python_version),
            ("PACKAGE", package_name),
        ]);
        let gitlab_template = Path::new(name).join(".gitlab-ci.yml").display().to_string();
        let file_ret = render_template("gitlabcicd.hbs", &gitlab_template, data, false);
        if !file_ret {
            error("`.gitlab-ci.yml` render failed".to_string());
            exit_status = 9;
        }
    } else if ci.as_str().to_lowercase() != "none" {
        warning(format!("`{ci}` is not recognized as remote CI"));
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, ci).as_str());
    Ok(((), exit_status))
}

// Project GitLab/GitHub
pub fn prj_remote(root: &str, name: &str, shortcut: &String) -> ProjectResult<GitInfo> {
    // Check psp log for update
    let log_step = "prj_remote";
    let mut exit_status: ExitStatus = 0;
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            let values: Vec<&str> = v.split(" ").collect();
            return Ok((values[0].to_string(), values[1].to_string(), 0));
        }
    }
    let mut git_user = "None".to_string();
    let git_remote;
    let options = vec!["None", "GitHub", "GitLab", "Custom"];
    // Check environment variable
    let psp_config = read_psp_config()?;
    let env_remote = var("PSP_GIT_REMOTE").ok();
    let remote = if let Some(env_remote) = env_remote {
        info(format!("git remote provider: {env_remote}"));
        env_remote
    } else if !&psp_config.is_empty()
        && !psp_config.get("git").is_none()
        && !psp_config
            .get("git")
            .unwrap()
            .get("remote_provider")
            .is_none()
    {
        let config_remote = &psp_config["git"]["remote_provider"].as_str().unwrap();
        info(format!("git remote provider: {config_remote}"));
        config_remote.to_string()
    } else if shortcut == "quick" {
        "None".to_string()
    } else {
        prompt_select("Select git remote provider:", options, "None")
    };
    if !is_none(&remote) {
        // Custom
        if remote.as_str().to_lowercase() == "custom" {
            let env_git_server = var("PSP_GIT_CUSTOM").ok();
            let mut git_custom = if let Some(env_git_server) = env_git_server {
                info(format!("git server: {env_git_server}"));
                env_git_server
            } else if !&psp_config.is_empty()
                && !psp_config.get("git").is_none()
                && !psp_config
                    .get("git")
                    .unwrap()
                    .get("custom_server")
                    .is_none()
            {
                let config_custom = &psp_config["git"]["custom_server"].as_str().unwrap();
                info(format!("git server: {config_custom}"));
                config_custom.to_string()
            } else {
                String::new()
            };
            while git_custom.is_empty() {
                git_custom = prompt_text(
                    "FQDN of custom git server:",
                    "None",
                    "Type FQDN of custom git server",
                );
                if git_custom.is_empty() {
                    warning("The FQDN server must not be empty".to_string());
                }
            }
            git_remote = git_custom.to_lowercase().replace(" ", "");
        } else {
            git_remote = remote.to_owned().to_lowercase().replace(" ", "") + ".com";
        }
        // Check environment variable
        let env_git_user = if !&psp_config.is_empty()
            && !psp_config.get("git").is_none()
            && !psp_config.get("git").unwrap().get("user").is_none()
        {
            Some(psp_config["git"]["user"].as_str().unwrap().to_string())
        } else {
            var("PSP_GIT_USER").ok()
        };
        // Username of remote git service
        let mut username = if let Some(env_git_user) = env_git_user {
            info(format!("git username: {env_git_user}"));
            env_git_user
        } else {
            String::new()
        };
        while username.is_empty() {
            username = prompt_text(
                format!("Username of `{git_remote}`:").as_str(),
                "None",
                "Type username without spaces",
            );
            if username.is_empty() {
                warning("The username must not be empty".to_string());
            }
        }
        git_user = username.to_owned().replace(" ", "");
        // Add a git remote path
        let remote_path = format!(
            "git@{}:{}/{}.git",
            git_remote,
            git_user,
            name.to_lowercase()
        );
        // Test if remote has already been set
        let git_bin = "git";
        let mut origin_exists = make_command(
            git_bin,
            root,
            root,
            vec!["remote".to_string(), "-v".to_string()],
            false,
        );
        let output = origin_exists.output().expect("git should be installed");
        // Check if the command exits successfully
        if !output.status.success() {
            error("something wrong with `git remote -v`".to_string());
            exit_status = 4;
        }
        let git_verb;
        if output.stdout.len() > 0 {
            git_verb = "set-url"
        } else {
            git_verb = "add"
        }
        // Set origin remote repository
        let mut origin = make_command(
            git_bin,
            root,
            root,
            vec![
                "remote".to_string(),
                git_verb.to_string(),
                "origin".to_string(),
                remote_path,
            ],
            false,
        );
        let output = origin.output().expect("git should be installed");
        // Check if the command exits successfully
        if !output.status.success() {
            error(format!(
                "username of remote repository `{}` setting failed",
                remote.to_lowercase()
            ));
            exit_status = 4;
        }
        // Make remote files and folders
        // GitLab
        if remote.as_str().to_lowercase() == "gitlab" {
            let issue_folder = Path::new(root)
                .join(remote.to_lowercase())
                .join("issue_templates");
            let merge_folder = Path::new(root)
                .join(remote.to_lowercase())
                .join("merge_request_templates");
            let dir_ret = make_dirs(issue_folder.display().to_string().as_str());
            if let Err(e) = dir_ret {
                error(format!("{e}"));
                exit_status = 4;
            }
            let dir_ret = make_dirs(merge_folder.display().to_string().as_str());
            if let Err(e) = dir_ret {
                error(format!("{e}"));
                exit_status = 4;
            }
            // Create a data map with variables
            let data = HashMap::from([
                ("SIGNATURE", SIGNATURE),
                ("VERSION", VERSION),
                ("PACKAGE", name),
            ]);
            // Feature template
            let gitlab_feature_template = issue_folder.join("feature.md").display().to_string();
            let file_ret = render_template(
                "gitlab_feature.hbs",
                &gitlab_feature_template,
                data.clone(),
                false,
            );
            if !file_ret {
                error("`feature.md` render failed".to_string());
                exit_status = 4;
            }
            // Bug template
            let gitlab_bug_template = issue_folder.join("bug.md").display().to_string();
            let file_ret =
                render_template("gitlab_bug.hbs", &gitlab_bug_template, data.clone(), false);
            if !file_ret {
                error("`bug.md` render failed".to_string());
                exit_status = 4;
            }
            // Merge template
            let gitlab_merge_template = merge_folder.join("merge.md").display().to_string();
            let file_ret = render_template(
                "gitlab_merge.hbs",
                &gitlab_merge_template,
                data.clone(),
                false,
            );
            if !file_ret {
                error("`merge.md` render failed".to_string());
                exit_status = 4;
            }
        // GitHub
        } else if remote.as_str().to_lowercase() == "github" {
            let issue_folder = Path::new(root).join(".github").join("ISSUE_TEMPLATE");
            let merge_folder = Path::new(root)
                .join(".github")
                .join("PULL_REQUEST_TEMPLATE");
            let dir_ret = make_dirs(issue_folder.display().to_string().as_str());
            if let Err(e) = dir_ret {
                error(format!("{e}"));
                exit_status = 4;
            }
            let dir_ret = make_dirs(merge_folder.display().to_string().as_str());
            if let Err(e) = dir_ret {
                error(format!("{e}"));
                exit_status = 4;
            }
            // Create a data map with variables
            let data = HashMap::from([
                ("SIGNATURE", SIGNATURE),
                ("VERSION", VERSION),
                ("PACKAGE", name),
                ("USERNAME", username.as_str()),
            ]);
            // Feature template
            let github_feature_template = issue_folder.join("feature.yml").display().to_string();
            let file_ret = render_template(
                "github_feature.hbs",
                &github_feature_template,
                data.clone(),
                false,
            );
            if !file_ret {
                error("`feature.yml` render failed".to_string());
                exit_status = 4;
            }
            // Bug template
            let github_bug_template = issue_folder.join("bug.yml").display().to_string();
            let file_ret =
                render_template("github_bug.hbs", &github_bug_template, data.clone(), false);
            if !file_ret {
                error("`bug.yml` render failed".to_string());
                exit_status = 4;
            }
            // Merge template
            let github_merge_template = merge_folder
                .join("pull_request_template.md")
                .display()
                .to_string();
            let file_ret = render_template(
                "github_merge.hbs",
                &github_merge_template,
                data.clone(),
                false,
            );
            if !file_ret {
                error("`pull_request_template.yml` render failed".to_string());
                exit_status = 4;
            }
        } else {
            if remote.to_lowercase() != "custom" {
                warning(format!(
                    "`{remote}` is not recognized as remote git provider"
                ));
            }
        }
    }
    // Write psp log
    write_log(
        LOGFILE,
        format!("{}: {} {}", log_step, remote, git_user).as_str(),
    );
    Ok((remote, git_user, exit_status))
}

// Project tox
pub fn prj_tox(
    name: &str,
    venv: bool,
    deps: &Vec<String>,
    shortcut: &String,
) -> ProjectResult<ToxStatus> {
    let mut exit_status: ExitStatus = 0;
    // Check psp log for update
    let log_step = "prj_tox";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            return Ok((v.parse::<bool>()?, exit_status));
        }
    }
    // Check environment variable
    let psp_config = read_psp_config()?;
    let env_tox = var("PSP_TOX").unwrap_or("false".to_string()).parse().ok();
    let env_pm = if !&psp_config.is_empty()
        && !psp_config.get("dependencies").is_none()
        && !psp_config
            .get("dependencies")
            .unwrap()
            .get("manager")
            .is_none()
    {
        Some(
            psp_config["dependencies"]["manager"]
                .as_str()
                .unwrap()
                .to_string(),
        )
    } else {
        var("PSP_PACKAGE_MANAGER").ok()
    };
    let confirm = if let Some(true) = env_tox {
        info(format!("configure tox: {}", env_tox.unwrap().to_string()));
        true
    } else if !&psp_config.is_empty()
        && !psp_config.get("project").is_none()
        && !psp_config.get("tests").unwrap().get("tox").is_none()
    {
        let config_tox = &psp_config["tests"].get("tox").unwrap().as_bool().unwrap();
        info(format!("configure tox: {config_tox}"));
        config_tox.to_owned()
    } else if shortcut == "quick" || shortcut == "simple" {
        false
    } else if shortcut == "full" {
        true
    } else {
        prompt_confirm("Do you want to configure tox?", false, "None")
    };
    // Create tox ini
    if confirm {
        let bin = if let Some(env_pm) = &env_pm {
            env_pm.as_str()
        } else {
            PIP_BIN
        };
        // Install tox
        let mut pm = make_pm(
            bin,
            name,
            name,
            vec!["tox".to_string(), "pytest".to_string()],
            venv,
        );
        let output = pm
            .output()
            .expect(format!("{bin} should be installed").as_str());
        // Check if the command exits successfully
        if !output.status.success() {
            error("`tox` installation failed".to_string());
            return Ok((false, 8));
        }
        // Create a data map with variables
        let python_version = format!("py{}", get_python_version().replace(".", ""));
        let dependencies = deps
            .iter()
            .map(|s| {
                if !is_none(&s) {
                    format!("\t{s}")
                } else {
                    String::new()
                }
            })
            .collect::<Vec<String>>()
            .join("\n");
        let data = HashMap::from([
            ("SIGNATURE", SIGNATURE),
            ("VERSION", VERSION),
            ("PYTHON", python_version.as_str()),
            ("DEPS", dependencies.as_str()),
        ]);
        // Tox template
        let tox_template = Path::new(name).join("tox.ini").display().to_string();
        let file_ret = render_template("tox.hbs", &tox_template, data.clone(), true);
        if !file_ret {
            error("`tox.ini` render failed".to_string());
            exit_status = 8;
        }
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, confirm).as_str());
    Ok((confirm, exit_status))
}

// Project documentation site generator
pub fn prj_docs(root: &str, name: &str, venv: bool, shortcut: &String) -> ProjectResult<DocStatus> {
    // Check psp log for update
    let mut exit_status: ExitStatus = 0;
    let log_step = "prj_docs";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            return Ok((v, exit_status));
        }
    }
    let options = vec!["None", "Sphinx", "MKDocs"];
    // Check environment variable
    let psp_config = read_psp_config()?;
    let env_docs = var("PSP_DOCS").ok();
    let env_pm = if !&psp_config.is_empty()
        && !psp_config.get("dependencies").is_none()
        && !psp_config
            .get("dependencies")
            .unwrap()
            .get("manager")
            .is_none()
    {
        Some(
            psp_config["dependencies"]["manager"]
                .as_str()
                .unwrap()
                .to_string(),
        )
    } else {
        var("PSP_PACKAGE_MANAGER").ok()
    };
    let docs = if let Some(env_docs) = env_docs {
        info(format!("documentation generator: {env_docs}"));
        env_docs
    } else if !&psp_config.is_empty()
        && !psp_config.get("project").is_none()
        && !psp_config.get("project").unwrap().get("docs").is_none()
    {
        let config_docs = &psp_config["project"]["docs"].as_str().unwrap();
        info(format!("documentation generator: {config_docs}"));
        config_docs.to_string()
    } else if shortcut == "simple" {
        "None".to_string()
    } else {
        prompt_select("Select documentation generator:", options, "None")
    };
    if !is_none(docs.as_str()) {
        let docs_home = Path::new(root).join("docs");
        let docs_folder = docs_home.as_path();
        // Check if folder docs exist
        if docs_folder.exists() {
            let folder_result = remove_dir_all(docs_folder);
            if let Err(e) = folder_result {
                error(format!("{e}"));
                exit_status = 7;
            }
        }
        // Create a docs folder
        let docs_folder = make_dirs(docs_folder.display().to_string().as_str());
        if let Err(e) = docs_folder {
            error(format!("{e}"));
            exit_status = 7;
        }
        let bin = if let Some(env_pm) = &env_pm {
            env_pm.as_str()
        } else {
            PIP_BIN
        };
        if docs.as_str().to_lowercase() == "sphinx" {
            // Install sphinx
            let mut pm = make_pm(bin, root, root, vec!["sphinx".to_string()], venv);
            let output = pm
                .output()
                .expect(format!("{bin} should be installed").as_str());
            // Check if the command exits successfully
            if !output.status.success() {
                error("`sphinx` installation failed".to_string());
                exit_status = 7;
            }
            // Check the version of a Python project
            let pyver = env_pyversion();
            // Start documentation
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            let sphinx_bin = "sphinx-quickstart";
            #[cfg(target_os = "windows")]
            let sphinx_bin = "sphinx-quickstart.exe";
            let args = vec![
                "--quiet".to_string(),
                "--sep".to_string(),
                format!("--project={}", name.to_lowercase()),
                "--author=''".to_string(),
                format!("-v='{pyver}'"),
                "--ext-autodoc".to_string(),
                "--ext-doctest".to_string(),
                "--ext-viewcode".to_string(),
                "--makefile".to_string(),
                "--quiet".to_string(),
                "--sep".to_string(),
            ];
            let mut sphinx_quickstart = make_command(
                sphinx_bin,
                root,
                docs_home.display().to_string().as_str(),
                args,
                venv,
            );
            let output = sphinx_quickstart
                .output()
                .expect(format!("{sphinx_bin} should be installed").as_str());
            if !output.status.success() {
                error("`sphinx` documentation creation failed".to_string());
                exit_status = 7;
            }
        } else if docs.as_str().to_lowercase() == "mkdocs" {
            // Install mkdocs
            let mut pm = make_pm(bin, root, root, vec!["mkdocs".to_string()], venv);
            let output = pm
                .output()
                .expect(format!("{bin} should be installed").as_str());
            // Check if the command exits successfully
            if !output.status.success() {
                error("`mkdocs` installation failed".to_string());
                exit_status = 7;
            }
            // Start documentation
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            let mkdocs_bin = "mkdocs";
            #[cfg(target_os = "windows")]
            let mkdocs_bin = "mkdocs.exe";
            let args = vec!["new".to_string(), "--quiet".to_string(), ".".to_string()];
            let mut mkdocs_new = make_command(mkdocs_bin, root, root, args, venv);
            let output = mkdocs_new
                .output()
                .expect(format!("{mkdocs_bin} should be installed").as_str());
            // Check if the command exits successfully
            if !output.status.success() {
                error("`mkdocs` documentation creation failed".to_string());
                exit_status = 7;
            }
        } else if docs.as_str().to_lowercase() != "none" {
            warning(format!(
                "`{docs}` is not recognized as documentation generator"
            ));
        }
        // Link requirements
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            use std::{env, os::unix::fs::symlink};
            let cwd = env::current_dir().ok();
            env::set_current_dir(&docs_home).ok();
            let requirements_file = Path::new("..").join("requirements.txt");
            if requirements_file.exists() {
                symlink(requirements_file, docs_home.join("requirements.txt")).ok();
            }
            env::set_current_dir(&cwd.unwrap()).ok();
        }
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, docs).as_str());
    Ok((docs, exit_status))
}

// Project common files
pub fn prj_files(
    root: &str,
    name: &str,
    container: bool,
    shortcut: &String,
) -> ProjectResult<CommonFilesStatus> {
    let mut exit_status: ExitStatus = 0;
    // Check psp log for update
    let log_step = "prj_files";
    if check_log(log_step, LOGFILE) {
        return Ok(((), exit_status));
    }
    // Check environment variable
    let psp_config = read_psp_config()?;
    let env_files = var("PSP_FILES").unwrap_or("false".to_string()).parse().ok();
    let confirm = if let Some(true) = env_files {
        info(format!(
            "common files creation: {}",
            env_files.unwrap().to_string()
        ));
        true
    } else if !&psp_config.is_empty()
        && !psp_config.get("project").is_none()
        && !psp_config
            .get("project")
            .unwrap()
            .get("common_files")
            .is_none()
    {
        let config_files = &psp_config["project"]
            .get("common_files")
            .unwrap()
            .as_bool()
            .unwrap();
        info(format!("tests enable: {config_files}"));
        config_files.to_owned()
    } else if shortcut == "quick" || shortcut == "full" {
        true
    } else if shortcut == "simple" {
        false
    } else {
        prompt_confirm(
            "Do you want to create common files?",
            true,
            "Create README, CONTRIBUTING, CODE_OF_CONDUCT and CHANGES",
        )
    };
    if confirm {
        // Check the version of a Python project
        let pyver = env_pyversion();
        let container_enable = if container { "true" } else { "" };
        // Create a data map with variables
        let data = HashMap::from([
            ("SIGNATURE", SIGNATURE),
            ("VERSION", VERSION),
            ("PACKAGE", name),
            ("PRJVERSION", pyver.as_str()),
            ("CONTAINER", container_enable),
        ]);
        // README template
        let readme_template = Path::new(root).join("README.md").display().to_string();
        let file_ret = render_template("readme.hbs", &readme_template, data.clone(), false);
        if !file_ret {
            error("`README.md` render failed".to_string());
            exit_status = 14;
        }
        // CHANGES template
        let changes_template = Path::new(root).join("CHANGES.md").display().to_string();
        let file_ret = render_template("changes.hbs", &changes_template, data.clone(), false);
        if !file_ret {
            error("`CHANGES.md` render failed".to_string());
            exit_status = 14;
        }
        // CONTRIBUTING template
        let contributing_template = Path::new(root)
            .join("CONTRIBUTING.md")
            .display()
            .to_string();
        let file_ret = render_template(
            "contributing.hbs",
            &contributing_template,
            data.clone(),
            false,
        );
        if !file_ret {
            error("`CONTRIBUTING.md` render failed".to_string());
            exit_status = 14;
        }
        // CODE_OF_CONDUCT template
        let code_of_conduct_template = Path::new(root)
            .join("CODE_OF_CONDUCT.md")
            .display()
            .to_string();
        let file_ret = render_template(
            "code_of_conduct.hbs",
            &code_of_conduct_template,
            data.clone(),
            false,
        );
        if !file_ret {
            error("`CODE_OF_CONDUCT.md` render failed".to_string());
            exit_status = 14;
        }
        // SAMPLE template
        let sample_dir = Path::new(root).join("samples");
        // Check if sample folder exist
        let dir_ret = make_dirs(sample_dir.display().to_string().as_str());
        if let Err(e) = dir_ret {
            error(format!("{e}"));
        }
        let contributing_template = sample_dir
            .join(format!("{name}_sample.py"))
            .display()
            .to_string();
        let file_ret = render_template("sample.hbs", &contributing_template, data.clone(), false);
        if !file_ret {
            error(format!("`{name}_sample.py` render failed"));
            exit_status = 14;
        }
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, confirm).as_str());
    Ok(((), exit_status))
}

// Project license
pub fn prj_license(name: &str, shortcut: &String, author: &String) -> ProjectResult<LicenseInfo> {
    let mut exit_status: ExitStatus = 0;
    // Check psp log for update
    let log_step = "prj_license";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            return Ok((v, exit_status));
        }
    }
    // Check author
    let author = if is_none(author) {
        "<maintainers>"
    } else {
        author
    };

    // Select license
    let options = vec![
        "None",
        "MIT",
        "Apache",
        "Mozilla",
        "Creative Commons",
        "Gnu Public License",
    ];
    // Check environment variable
    let psp_config = read_psp_config()?;
    let env_license = var("PSP_LICENSE").ok();
    let license = if let Some(env_license) = env_license {
        info(format!("license: {env_license}"));
        env_license
    } else if !&psp_config.is_empty()
        && !psp_config.get("project").is_none()
        && !psp_config.get("project").unwrap().get("license").is_none()
    {
        let config_license = &psp_config["project"]["license"].as_str().unwrap();
        info(format!("license: {config_license}"));
        config_license.to_string()
    } else if shortcut == "simple" {
        "None".to_string()
    } else {
        prompt_select("Select license:", options, "None")
    };
    if !is_none(license.as_str()) {
        let mut license_file = String::new();
        if license.to_lowercase() == "mit" {
            license_file.push_str("mit.hbs");
        } else if license.to_lowercase() == "apache" {
            license_file.push_str("apache.hbs");
        } else if license.to_lowercase() == "creative commons" || license.to_lowercase() == "cc" {
            license_file.push_str("cc.hbs");
        } else if license.to_lowercase() == "mozilla" {
            license_file.push_str("mozilla.hbs");
        } else if license.to_lowercase() == "gnu public license" || license.to_lowercase() == "gpl"
        {
            license_file.push_str("gplv3.hbs");
        } else {
            warning(format!("`{license}` is not recognized as a valid license"));
        }
        let license_template = Path::new(name).join(&license_file).display().to_string();
        // Create a data map with variables
        let package_name = Path::new(name).file_name().unwrap().to_str().unwrap();
        let data = HashMap::from([
            ("SIGNATURE", SIGNATURE),
            ("VERSION", VERSION),
            ("AUTHOR", author),
            ("PACKAGE", package_name),
        ]);
        let file_ret = render_template(
            &license_file,
            &license_template.replace(&license_file, "LICENSE.md"),
            data,
            true,
        );
        if !file_ret {
            error("`LICENSE.md` render failed".to_string());
            exit_status = 10;
        }
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, license).as_str());
    Ok((license, exit_status))
}

// Project pypi dependencies
pub fn prj_pypi(root: &str, venv: bool, shortcut: &String) -> ProjectResult<PyPiStatus> {
    let mut exit_status: ExitStatus = 0;
    // Check psp log for update
    let log_step = "prj_pypi";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            return Ok((v.parse::<bool>()?, exit_status));
        }
    }
    // Check environment variable
    let psp_config = read_psp_config()?;
    let env_pypi = var("PSP_PYPI").unwrap_or("false".to_string()).parse().ok();
    let env_pm = if !&psp_config.is_empty()
        && !psp_config.get("dependencies").is_none()
        && !psp_config
            .get("dependencies")
            .unwrap()
            .get("manager")
            .is_none()
    {
        Some(
            psp_config["dependencies"]["manager"]
                .as_str()
                .unwrap()
                .to_string(),
        )
    } else {
        var("PSP_PACKAGE_MANAGER").ok()
    };
    let mut ret = false;
    let confirm = if let Some(true) = env_pypi {
        info(format!(
            "install publish packages: {}",
            env_pypi.unwrap().to_string()
        ));
        true
    } else if !&psp_config.is_empty()
        && !psp_config.get("dependencies").is_none()
        && !psp_config
            .get("dependencies")
            .unwrap()
            .get("build_publish")
            .is_none()
    {
        let config_build = &psp_config["dependencies"]
            .get("build_publish")
            .unwrap()
            .as_bool()
            .unwrap();
        info(format!("install publish packages: {config_build}"));
        config_build.to_owned()
    } else if shortcut == "quick" || shortcut == "full" {
        true
    } else if shortcut == "simple" {
        false
    } else {
        prompt_confirm(
            "Do you want to install dependencies to publish on pypi?",
            true,
            "None",
        )
    };
    if confirm {
        let bin = if let Some(env_pm) = &env_pm {
            env_pm.as_str()
        } else {
            PIP_BIN
        };
        // Install twine and build
        let mut pm = make_pm(
            bin,
            root,
            root,
            vec!["twine".to_string(), "build".to_string()],
            venv,
        );
        let output = pm
            .output()
            .expect(format!("{bin} should be installed").as_str());
        // Check if the command exits successfully
        if !output.status.success() {
            error("`twine` and/or `build` installation failed".to_string());
            exit_status = 11;
        } else {
            ret = true;
        }
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, ret).as_str());
    Ok((ret, exit_status))
}

// Project Docker/Podman
pub fn prj_container(root: &str, name: &str, shortcut: &String) -> ProjectResult<ContainerStatus> {
    let mut exit_status: ExitStatus = 0;
    // Check psp log for update
    let log_step = "prj_container";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            return Ok((v.parse::<bool>()?, exit_status));
        }
    }
    // Check environment variable
    let ret;
    let psp_config = read_psp_config()?;
    let env_container = var("PSP_CONTAINER")
        .unwrap_or("false".to_string())
        .parse()
        .ok();
    let confirm = if let Some(true) = env_container {
        info(format!(
            "create container files: {}",
            env_container.unwrap().to_string()
        ));
        true
    } else if !&psp_config.is_empty()
        && !psp_config.get("project").is_none()
        && !psp_config
            .get("project")
            .unwrap()
            .get("container")
            .is_none()
    {
        let config_container = &psp_config["project"]
            .get("container")
            .unwrap()
            .as_bool()
            .unwrap();
        info(format!("create container files: {config_container}"));
        config_container.to_owned()
    } else if shortcut == "quick" || shortcut == "full" {
        true
    } else if shortcut == "simple" {
        false
    } else {
        prompt_confirm(
            "Do you want to create a Dockerfile and Containerfile?",
            true,
            "None",
        )
    };
    if confirm {
        // Create a data map with variables
        let data = HashMap::from([
            ("SIGNATURE", SIGNATURE),
            ("VERSION", VERSION),
            ("PACKAGE", name),
        ]);
        let container_template = Path::new(root).join("Dockerfile").display().to_string();
        let file_ret = render_template(
            "containerfile.hbs",
            &container_template,
            data.clone(),
            false,
        );
        // Copy Dockerfile to Containerfile
        copy(
            &container_template,
            &container_template.replace("Dockerfile", "Containerfile"),
        )
        .ok();
        if !file_ret {
            error("`Dockerfile` render failed".to_string());
            exit_status = 13;
        }
        // Create .dockerignore/.containerignore
        let container_ignore_template = Path::new(root).join(".dockerignore").display().to_string();
        let file_ret = render_template(
            "container_ignore.hbs",
            &container_ignore_template,
            data.clone(),
            false,
        );
        // Copy .dockerignore to .containerignore
        copy(
            &container_ignore_template,
            &container_ignore_template.replace(".dockerignore", ".containerignore"),
        )
        .ok();
        if !file_ret {
            error("`.dockerignore` render failed".to_string());
            exit_status = 13;
        }
        ret = true;
    } else {
        ret = false;
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, ret).as_str());
    Ok((ret, exit_status))
}

// Project Makefile
pub fn prj_makefile(
    root: &str,
    name: &str,
    tests: bool,
    build: bool,
    container: bool,
    dependencies: bool,
) -> ProjectResult<MakeStatus> {
    let mut exit_status: ExitStatus = 0;
    // Set options for make
    let mut make_options = vec!["help", "all", "run", "clean"];
    // Create a data map with variables
    let mut data = HashMap::from([
        ("SIGNATURE", SIGNATURE),
        ("VERSION", VERSION),
        ("PACKAGE", name),
    ]);
    let container_value = format!(
        "
container:
\tpodman build . -t {name}:latest || docker build . -t {name}:latest"
    );

    // Check dependencies argument
    if dependencies {
        make_options.push("init");
        let init_value = "
init:
ifneq ('$(wildcard ${VENV}/bin/${PIP})','')
\t${VENV}/bin/${PIP} install -r requirements.txt
else
\t${PIP} install -r requirements.txt
endif";
        data.insert("INIT", init_value);
    }
    if tests {
        make_options.push("test");
        let test_value = "
test:
ifneq ('$(wildcard ${VENV}/bin/${PYTHON})','')
\t${VENV}/bin/${PYTHON} -m unittest
else
\t${PYTHON} -m unittest
endif";
        data.insert("TEST", test_value);
    }
    if build {
        make_options.push("build");
        make_options.push("deploy");
        let build_value = "
build:
ifneq ('$(wildcard ${VENV}/bin/${PYTHON})','')
\t${VENV}/bin/${PYTHON} -m build
else
\t${PYTHON} -m build
endif

deploy:
ifneq ('$(wildcard ${VENV}/bin/${PYTHON})','')
\t${VENV}/bin/${PYTHON} -m twine upload dist/*
else
\t${PYTHON} -m twine upload dist/*
endif";
        data.insert("BUILD", build_value);
    }
    if container {
        make_options.push("container");
        data.insert("CONTAINER", container_value.as_str());
    }
    let options = make_options.join(" ");
    let actions = make_options.join("|");
    data.insert("OPTIONS", options.as_str());
    data.insert("ACTIONS", actions.as_str());
    let makefile_template = Path::new(root).join("Makefile").display().to_string();
    let file_ret = render_template("makefile.hbs", &makefile_template, data.clone(), false);
    if !file_ret {
        error("`Makefile` render failed".to_string());
        exit_status = 15;
    }
    Ok(((), exit_status))
}

pub fn prj_ai(root: &str, name: &str, shortcut: &String) -> ProjectResult<AIStatus> {
    let mut exit_status: ExitStatus = 0;
    // Check psp log for update
    let log_step = "prj_ai";
    if check_log(log_step, LOGFILE) {
        let log_content = read_log(LOGFILE);
        let value = get_log_value(log_step, log_content?.as_str());
        if let Some(v) = value {
            return Ok((v.parse::<bool>()?, exit_status));
        }
    }
    // Check environment variable
    let ret;
    let psp_config = read_psp_config()?;
    let env_container = var("PSP_AI").unwrap_or("false".to_string()).parse().ok();
    let confirm = if let Some(true) = env_container {
        info(format!(
            "create AI files: {}",
            env_container.unwrap().to_string()
        ));
        true
    } else if !&psp_config.is_empty()
        && !psp_config.get("project").is_none()
        && !psp_config.get("project").unwrap().get("ai").is_none()
    {
        let config_ai = &psp_config["project"].get("ai").unwrap().as_bool().unwrap();
        info(format!("create AI files: {config_ai}"));
        config_ai.to_owned()
    } else if shortcut == "quick" || shortcut == "full" {
        true
    } else if shortcut == "simple" {
        false
    } else {
        prompt_confirm(
            "Do you want to create a AI files?",
            true,
            "Create SKILLS, AGENTS and LLMs files",
        )
    };
    if confirm {
        // Create a data map with variables
        let builder = env_pybuild();
        let python = get_python_version();
        let profile = env_profile();
        let data = HashMap::from([
            ("SIGNATURE", SIGNATURE),
            ("VERSION", VERSION),
            ("PACKAGE", name),
            ("PY_BUILDER", &builder),
            ("PYTHON", &python),
            ("PROFILE", &profile),
        ]);
        // SKILLS.md
        let skills_template = Path::new(root).join("SKILLS.md").display().to_string();
        let file_ret = render_template("skills.hbs", &skills_template, data.clone(), false);
        if !file_ret {
            error("`SKILLS.md` render failed".to_string());
            exit_status = 16;
        }
        // AGENTS.md
        let agents_template = Path::new(root).join("AGENTS.md").display().to_string();
        let file_ret = render_template("agents.hbs", &agents_template, data.clone(), false);
        if !file_ret {
            error("`AGENTS.md` render failed".to_string());
            exit_status = 16;
        }
        // llms.txt
        let llms_template = Path::new(root).join("llms.txt").display().to_string();
        let file_ret = render_template("llms.hbs", &llms_template, data.clone(), false);
        if !file_ret {
            error("`llms.txt` render failed".to_string());
            exit_status = 16;
        }
        ret = true;
    } else {
        ret = false;
    }
    // Write psp log
    write_log(LOGFILE, format!("{}: {}", log_step, ret).as_str());
    Ok((ret, exit_status))
}
