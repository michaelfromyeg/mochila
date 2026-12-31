//! `mochila import ~/.pi` and `~/.omp`: the setup someone has in pi or oh-my-pi, or a
//! project's `.pi` or `.omp`. Both write variables as `${NAME}`, mochila's own way.

use crate::core::diagnostics::Result;
use crate::kit::import::{Setup, SetupDir, SetupSource, is_dir, named_objects, read_config};

pub const PI_SETUP: SetupSource = SetupSource {
    user: &[".pi/agent", ".pi"],
    project: Some(".pi"),
    home_file: None,
    read: |at, setup| {
        read_shared(at, setup)?;
        setup.commands(&at.within("prompts"))?;
        read_servers(at, setup)?;
        if is_dir(&at.within("extensions")) {
            setup.warn("pi's extensions are TypeScript it runs itself; not imported");
        }
        Ok(())
    },
};

pub const OMP_SETUP: SetupSource = SetupSource {
    user: &[".omp/agent", ".omp"],
    project: Some(".omp"),
    home_file: None,
    read: |at, setup| {
        read_shared(at, setup)?;
        setup.agents(&at.within("agents"))?;
        setup.commands(&at.within("commands"))?;
        read_servers(at, setup)?;
        if is_dir(&at.within("hooks")) || is_dir(&at.within("extensions")) {
            setup.warn(
                "oh-my-pi's hooks and extensions are TypeScript it runs itself; not imported",
            );
        }
        Ok(())
    },
};

fn read_shared(at: &SetupDir, setup: &mut Setup) -> Result<()> {
    let agents_md = if at.user {
        at.within("AGENTS.md")
    } else {
        at.beside("AGENTS.md")
    };
    setup.instructions(&[agents_md], Vec::new())?;
    setup.skills(&at.dir)?;
    setup.skills(&at.beside(".agents"))
}

fn read_servers(at: &SetupDir, setup: &mut Setup) -> Result<()> {
    let config = read_config(&at.within("mcp.json"))?;
    for (name, cfg) in named_objects(config.as_ref(), "mcpServers") {
        setup.server(&name, cfg);
    }
    Ok(())
}
