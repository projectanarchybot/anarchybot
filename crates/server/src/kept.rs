//! What a person asks about what they keep to be written into pages, what they write in the forms
//! of the requests, and the profiles of the browser. Everything here is seen as whoever asks sees
//! it, never as another does.

use anarchy_core::{CoreError, PutCertificate, PutPassword};
use anarchy_store::{BrowserProfile, Ceilings};

use crate::{
    named,
    session::Session,
    wire::{Command, Payload},
};

impl Session {
    /// What changes what is kept answers with how it stands after.
    pub(crate) async fn kept(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        let by = self.who.other_than_owner();
        let mut certificate_problem = None;
        match command {
            Command::PutSitePassword {
                id,
                site,
                user,
                password,
                agent_ids,
                code_key,
                by_mail,
                ask_each,
            } => {
                let put = PutPassword {
                    id,
                    site,
                    user,
                    password,
                    agent_ids,
                    code_key,
                    by_mail,
                    ask_each,
                };
                core.put_site_password(person.clone(), put).await?;
            }
            Command::RemoveSitePassword { id } => {
                core.remove_site_password(person.clone(), id).await?;
            }
            Command::PutCertificate {
                id,
                file,
                password,
                agent_ids,
            } => {
                let put = PutCertificate {
                    id,
                    file,
                    password,
                    agent_ids,
                };
                certificate_problem = core.put_certificate(person.clone(), put).await?;
            }
            Command::RemoveCertificate { id } => {
                core.remove_certificate(person.clone(), id).await?;
            }
            Command::ImportSitePasswords { entries } => {
                core.import_site_passwords(person.clone(), entries).await?;
            }
            Command::PutCard {
                number,
                holder,
                expiry,
            } => {
                core.put_card(person.clone(), &number, &holder, &expiry)
                    .await?;
            }
            Command::RemoveCard => core.remove_card(person.clone()).await?,
            Command::SetCardCeilings {
                currency,
                each_limit,
                day_limit,
            } => {
                let ceilings = Ceilings {
                    currency,
                    each_limit,
                    day_limit,
                };
                core.set_card_ceilings(person.clone(), ceilings).await?;
            }
            Command::SetHiddenWord { word, hide } => {
                core.set_hidden_word(person.clone(), &word, hide).await?;
            }
            Command::PutPersonalData { data } => {
                core.put_personal_data(person.clone(), data).await?;
            }
            Command::WriteSignIn {
                approval_id,
                user,
                password,
                keep,
            } => {
                core.sign_in(approval_id, &user, password, keep, by).await?;
                return Ok(None);
            }
            Command::WritePayment { approval_id, code } => {
                core.pay(approval_id, code, by).await?;
                return Ok(None);
            }
            _ => {}
        }
        let unused = core.bot_limits(&person).await?.unused;
        let mut kept = core.kept_for_pages(person).await?;
        for site in &mut kept.sites {
            named::out_of_sight(&mut site.agent_ids, &unused);
        }
        for certificate in &mut kept.certificates {
            named::out_of_sight(&mut certificate.agent_ids, &unused);
        }
        kept.certificate_problem = certificate_problem;
        Ok(Some(Payload::Kept(kept)))
    }

    /// What changes a profile answers with those the person sees after.
    pub(crate) async fn profiles(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        match command {
            Command::PutBrowserProfile {
                id,
                name,
                color,
                private,
                proxy,
                proxy_user,
                password,
                home,
                agent_ids,
            } => {
                let profile = BrowserProfile {
                    id,
                    name,
                    color,
                    owner: person.clone(),
                    private,
                    proxy,
                    proxy_user,
                    proxy_local: false,
                    has_password: false,
                    home,
                    agent_ids,
                };
                core.put_browser_profile(person.clone(), profile, password)
                    .await?;
            }
            Command::RemoveBrowserProfile { id } => {
                core.remove_browser_profile(person.clone(), id).await?;
            }
            _ => {}
        }
        let unused = core.bot_limits(&person).await?.unused;
        let mut profiles = core.browser_profiles(person).await?;
        for profile in &mut profiles {
            named::out_of_sight(&mut profile.agent_ids, &unused);
        }
        Ok(Some(Payload::BrowserProfiles(profiles)))
    }
}
