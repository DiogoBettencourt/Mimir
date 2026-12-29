//! The syllables that names of systems are made of.
//!
//! A word is an onset, a vowel, a middle and an ending. Onsets and middles have only consonants,
//! and endings begin with a vowel, so a word can be taken apart in one way only. No ending belongs
//! to two sounds, so names with different sounds are never the same.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

pub const ONSETS: usize = 40;
pub const VOWELS: usize = 6;
pub const MIDDLES: usize = 48;
pub const ENDINGS: usize = 120;

/// How the names of a part of the galaxy sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sound {
    /// Easy to say, for everywhere without a sound of its own.
    #[default]
    Plain,
    /// Like an old empire that carves its names in stone.
    Solemn,
    /// Short and loud.
    Harsh,
    /// Long vowels that run into each other.
    Soft,
    /// Dry and old, as if read from a tomb.
    Ancient,
    /// Open and quick.
    Clipped,
}

/// The syllables of one sound.
pub struct Syllables {
    pub onsets: Vec<&'static str>,
    pub vowels: Vec<&'static str>,
    pub middles: Vec<&'static str>,
    pub endings: Vec<&'static str>,
}

impl Sound {
    pub const ALL: [Self; 6] = [
        Self::Plain,
        Self::Solemn,
        Self::Harsh,
        Self::Soft,
        Self::Ancient,
        Self::Clipped,
    ];

    pub fn syllables(self) -> &'static Syllables {
        static ALL: LazyLock<Vec<Syllables>> = LazyLock::new(|| {
            // A dash stands for nothing.
            let list =
                |text: &'static str| text.split(' ').map(|one| one.trim_matches('-')).collect();
            let read = |[onsets, vowels, middles, endings]: [&'static str; 4]| Syllables {
                onsets: list(onsets),
                vowels: list(vowels),
                middles: list(middles),
                endings: list(endings),
            };
            TEXTS.map(read).into_iter().collect()
        });
        &ALL[self as usize]
    }
}

/// Changing any of these changes the names of systems.
const TEXTS: [[&str; 4]; 6] = [
    // Plain
    [
        "- b br c cl d dr f fl g gl gr h j k kl kr l m n p pr r s sh sk sl sp st t th tr v w \
         wh y z bl fr cr",
        "a e i o u y",
        "b d f g k l m n p r s t v z th sh ll rr nn ss mm tt nd nt mb mp ng nk ld lt lv lm rd \
         rt rn rm rl rv rk rb st sk sp br dr tr gr ndr",
        "a e i o an en in on ar er ir or al el il ol am em im om ad ed id od ath eth ith oth \
         and end ind ond ast est ist ost ald eld ild old ash esh ish osh ask esk isk osk ard \
         erd ird ord ass ess iss oss aff eff iff off un yn ur yr ul yl um ym ud yd uth yth \
         und ynd ush ysh ust yst uss yss ea ay ee oa ean ayn een oan ear ayr eer oar eal ayl \
         eel oal ead ayd eed oad eath ayth eeth oath eand aynd eend oand east ayst eest oast \
         eam aym eem oam eash aysh eesh oash",
    ],
    // Solemn
    [
        "- b c cl cr d dr f fl g gl gr h j l m n p pl pr r s sc st t tr v vl gn chr ph pt th \
         sp str br fr z x vr",
        "a e i o u ae",
        "b c d f g l m n p r s t v x z ct ll mm nn rr ss tt sp mp nd nt lt lv rc rd rg rm rn \
         rt rv sc st str tr dr br cr gr pr bl gn pt ntr",
        "as es is os us ax ex ix ox ux ans ens ins ons uns ant ent int ont unt arn ern irn \
         orn urn act ect ict oct uct iu ia io eo ua uo ius ias ios eos uas uos iux iax iox \
         eox uax uox ium iam iom eom uam uom iun ian ion eon uan uon iur iar ior eor uar uor \
         iul ial iol eol ual uol iunt iant iont eont uant uont iud iad iod eod uad uod iust \
         iast iost eost uast uost iuth iath ioth eoth uath uoth iuns ians ions eons uans uons \
         iurn iarn iorn eorn uarn uorn iuct iact ioct eoct uact uoct ae eu aes eus aem eum",
    ],
    // Harsh
    [
        "- b bl br d dr g gh gl gn gr gz h j k kh kr m mr n r s sk skr sn sl sm st sg t thr \
         tr v vr z zg zr zh dh w",
        "a e i o u oo",
        "b bb bg d dd dg dr g gd gg gn gr k kk kr kt ld lg lk m mg mk n ng nk r rb rd rdr rg \
         rk rkr rz sh sk t tt z zg zz zd l rr ngr gz lz zr gl",
        "ak ek ik ok uk ook ag eg ig og ug oog akk ekk ikk okk ukk ookk agg egg igg ogg ugg \
         oogg az ez iz oz uz ooz azz ezz izz ozz uzz oozz arg erg irg org urg oorg arz erz \
         irz orz urz oorz ang eng ing ong ung oong ank enk ink onk unk oonk argh ergh irgh \
         orgh urgh oorgh agh egh igh ogh ugh oogh akz ekz ikz okz ukz ookz agz egz igz ogz \
         ugz oogz azk ezk izk ozk uzk oozk azg ezg izg ozg uzg oozg alg elg ilg olg ulg oolg \
         alk elk ilk olk ulk oolk ab eb ib ob ub oob abb ebb ibb obb ubb oobb",
    ],
    // Soft
    [
        "- b c ch d dh f fl g gl h j l ll m n ny ph r rh s sh sl t th thr v w wh br cl cr dr \
         fr gw hy ly sy vy my",
        "a e i ae ia ei",
        "d dh f l m n r s v th ph ld ldr lf ll lm ln lr lth lv lw mr nd ndr nn nr nth rd rdh \
         rf rl rm rn rr rth rv rw sh sl ss st thl thr vr br dr gl fr",
        "ael iel eil iael ail aen ien ein iaen ain aer ier eir iaer air aeth ieth eith iaeth \
         aith ies eis iaes ais aell iell eill iaell aill aenn ienn einn iaenn ainn aedh iedh \
         eidh iaedh aidh aesh iesh eish iaesh aish aelh ielh eilh iaelh ailh aerr ierr eirr \
         iaerr airr adh edh idh udh alh elh ilh ulh ann enn inn unn all ell ill ull arr err \
         irr urr ahl ehl ihl uhl anh enh inh unh arh erh irh urh arl erl irl url alth elth \
         ilth ulth anth enth inth unth arth erth irth urth alm elm ilm ulm arm erm irm urm \
         aln eln iln uln alw elw ilw ulw eall iall",
    ],
    // Ancient
    [
        "- b d dj h k kh m n p ph r s sh t th z zh ch x sn sk ks tr dr pt str thr ts w j g gh \
         kr f khr sm st hr dh",
        "a e i o u aa",
        "b d f h k m n p r s t x z kh kn kr ks kt nk nkh nn ph pt rkh rk rn rr rt sh sk st th \
         tr zr rs nt nd mn mh hm hn ht hr bt nf rm sm lt",
        "akh ekh ikh okh ukh aakh ahk ehk ihk ohk uhk aahk aht eht iht oht uht aaht apt ept \
         ipt opt upt aapt akt ekt ikt okt ukt aakt ahm ehm ihm ohm uhm aahm ankh enkh inkh \
         onkh unkh aankh arkh erkh irkh orkh urkh aarkh ahn ehn ihn ohn uhn aahn aph eph iph \
         oph uph aaph at et it ot ut aat ap ep ip op up aap att ett itt ott utt aatt amt emt \
         imt omt umt aamt art ert irt ort urt aart arkt erkt irkt orkt urkt aarkt atr etr itr \
         otr utr aatr aks eks iks oks uks aaks ats ets its ots uts aats aax aps eps ips ops \
         ups",
    ],
    // Clipped
    [
        "- b d f g h j k l m n p r s sh t v w z ch ts th kh ny ky my ry hy ty sy kw gw tw by \
         gy zh dh y ly vy",
        "a e i o u ai",
        "b d f g h j k l m n p r s sh t v w z ch ts dh th kh nd mb ng nk nt nch ns nj nz kk \
         tt ss pp mm nn ll rr sk lt rt lk rk rn ld rd",
        "au oi ui ou ao ue oe auk oik uik ouk uok aok oak uak uek oek aut oit uit out uot aot \
         oat uat uet oet aush oish uish oush uosh aosh uash uesh oesh aun oin uin oun aon uen \
         oen aul oil uil oul aol uel oel aur oir uir our aor uer oer aum oim uim oum aom uem \
         oem aung oing uing oung uong aong oang uang ueng oeng auh oih uih ouh uoh aoh oah \
         uah ueh oeh auts oits uits outs uots aots oats uats uets oets auth oith uith outh \
         aoth ueth oeth aus ois uis ous aos oas ues oes aud oid uid oud aod ued oed aup oip \
         uip oup",
    ],
];
