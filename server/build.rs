use std::{env, fs, path::PathBuf};

const AGENT_JAR: &str = "../agent/build/libs/pocketdeck-agent.jar";

fn main() {
    println!("cargo:rerun-if-changed={AGENT_JAR}");
    let target = PathBuf::from(env::var("OUT_DIR").unwrap()).join("pocketdeck-agent.jar");
    match fs::copy(AGENT_JAR, &target) {
        Ok(_) => {}
        Err(_) if env::var("PROFILE").is_ok_and(|profile| profile == "release") => {
            panic!("build the agent first (cd agent && ./gradlew jar): {AGENT_JAR} is missing");
        }
        Err(_) => {
            println!("cargo:warning={AGENT_JAR} not found; the sharper miniplayer needs the agent jar next to the exe");
            fs::write(&target, []).unwrap();
        }
    }
}
