use app::clock::now_ms;
use app::live::player::{PlayerReader, PlayerStage};
use app::live::source::NATIVE_EXES;
use app::live::tables::GUEST_BASE;
use app::live::{find_processes, open_process};

fn main() {
    let mut wanted: Vec<u32> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--pid" {
            if let Some(pid) = args.next().and_then(|p| p.parse().ok()) {
                wanted.push(pid);
            }
        }
    }
    if wanted.is_empty() {
        for exe in NATIVE_EXES {
            wanted.extend(find_processes(exe));
        }
    }
    if wanted.is_empty() {
        println!("stage no-game");
        std::process::exit(1);
    }
    for pid in wanted {
        let Ok(mem) = open_process(pid) else {
            println!("pid {pid}");
            println!("stage no-process");
            continue;
        };
        let mut reader = PlayerReader::new(GUEST_BASE);
        let mut player = reader.read(&*mem, now_ms());
        for _ in 0..200 {
            if player.is_some() || reader.stage() != PlayerStage::Scanning {
                break;
            }
            player = reader.read(&*mem, now_ms());
        }
        let Some(player) = player else {
            println!("pid {pid}");
            println!("stage {}", reader.stage().as_str());
            continue;
        };
        println!("pid {pid}");
        println!("stage ok");
        println!(
            "pos {:.2} {:.2} {:.2} {:.1}",
            player.pos.x, player.pos.y, player.pos.z, player.pos.yaw
        );
        println!("scene {}", player.scene.as_deref().unwrap_or("-"));
        return;
    }
    std::process::exit(1);
}
