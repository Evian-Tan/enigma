use crate::{
    catalog::BattleCatalog,
    engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

use super::{FieldCommand, FieldManager, FieldOperation};

const ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "ElectricFieldDuration"),
};

impl FieldManager {
    /// Round-end lifetime of electric fields. A field whose creator has fallen
    /// ends here too: officially 灰调蓝's 【涌动电场】 went with her, and 告死鸟
    /// laid a new one the next round start.
    pub(crate) fn electric_round_end(
        &self,
        catalog: BattleCatalog,
        creator_fallen: impl Fn(i64) -> bool,
    ) -> Vec<FieldCommand> {
        let mut commands = self
            .states()
            .filter(|field| catalog.is_electric_field(field.definition.field_id))
            .filter_map(|field| {
                let operation = match field.definition.duration {
                    _ if creator_fallen(field.create_uid) => FieldOperation::Remove,
                    1 => FieldOperation::Remove,
                    2.. => FieldOperation::ChangeDuration { delta: -1 },
                    _ => return None,
                };
                Some(FieldCommand {
                    origin: ORIGIN,
                    team: field.team,
                    operation,
                })
            })
            .collect::<Vec<_>>();
        commands.sort_by_key(|command| command.team);
        commands
    }
}
