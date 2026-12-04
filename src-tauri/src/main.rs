// Unconditional: the installed app must not open a console window. The attribute only has an effect on Windows targets.
#![windows_subsystem = "windows"]

fn main() {
    playright::run();
}
