//! Exchange calendars for the `fete` crate.
//!
//! Every calendar has its own function. [`find`] looks one up by id or by a
//! common name such as a MIC, and [`all`] lists them.
//!
//! ```
//! use fete::ScheduleExt;
//! use jiff::civil::date;
//!
//! let tokyo = fete_markets::find("XTKS").unwrap();
//! assert_eq!(tokyo.id(), "jp.tse");
//! assert_eq!(tokyo.next_open_day(date(2026, 4, 28)).unwrap(), date(2026, 4, 30));
//! ```
//!
//! Some calendars split the day into kinds of time. New York counts only
//! `regular` time as open, but [`Day::spans`](fete::Day::spans) also returns its
//! `pre` and `post` spans.
//!
//! ```
//! use fete::Schedule;
//! use jiff::civil::date;
//!
//! let day = fete_markets::new_york().day(date(2026, 11, 27)).unwrap();
//! let kinds: Vec<&str> = day.spans().iter().map(|span| span.kind()).collect();
//! assert_eq!(kinds, ["pre", "regular", "post"]);
//!
//! let regular = day.main_spans().next().unwrap();
//! assert_eq!(regular.end().strftime("%H:%M").to_string(), "13:00");
//! assert_eq!(day.reason(), Some("black-friday"));
//! ```
//!
//! The page of each calendar shows its definition, with its aliases, hours and
//! rules. A calendar that extends another lists only what differs. See the
//! [`fete`] docs for the questions a calendar can answer.
//!
//! Dates and hours follow the Python packages `pandas_market_calendars` and
//! `exchange_calendars`. Markets that announce their holidays year by year
//! return an error for dates after the last one known, usually the end of 2027.

#![warn(missing_docs)]

use std::{collections::HashMap, sync::LazyLock};

use fete::Calendar;

macro_rules! calendars {
    ($($(#[$doc:meta])* $name:ident: $file:literal $(extends $parent:ident)?,)*) => {
        $(
            $(#[$doc])*
            ///
            /// # Definition
            ///
            /// ```yaml
            #[doc = include_str!(concat!("../calendars/", $file))]
            /// ```
            pub fn $name() -> Calendar {
                static CALENDAR: LazyLock<Calendar> = LazyLock::new(|| {
                    load(include_str!(concat!("../calendars/", $file)), &[$($parent)?])
                });
                CALENDAR.clone()
            }
        )*

        /// Every calendar in this crate.
        pub fn all() -> impl ExactSizeIterator<Item = Calendar> {
            const CALENDARS: &[fn() -> Calendar] = &[$($name),*];
            CALENDARS.iter().map(|calendar| calendar())
        }
    };
}

/// Finds a calendar by its id or one of its aliases, such as `XLON`.
pub fn find(name: &str) -> Option<Calendar> {
    static INDEX: LazyLock<HashMap<String, Calendar>> = LazyLock::new(|| {
        let mut index = HashMap::new();
        for calendar in all() {
            index.insert(calendar.id().to_owned(), calendar.clone());
            for alias in calendar.aliases() {
                index.insert(alias.clone(), calendar.clone());
            }
        }
        index
    });
    INDEX.get(name).cloned()
}

fn load(yaml: &str, parents: &[fn() -> Calendar]) -> Calendar {
    let find_parent = |id: &str| {
        parents
            .iter()
            .map(|parent| parent())
            .find(|parent| parent.id() == id)
    };
    Calendar::from_yaml_with(yaml, find_parent).expect("bundled calendar is valid")
}

calendars! {
    /// Astana International Exchange.
    almaty: "almaty.yaml",

    /// Always open.
    always_open: "always-open.yaml",

    /// Euronext Amsterdam.
    amsterdam: "amsterdam.yaml",

    /// Athens Stock Exchange.
    athens: "athens.yaml",

    /// Stock Exchange of Thailand.
    bangkok: "bangkok.yaml",

    /// Belgrade Stock Exchange.
    belgrade: "belgrade.yaml",

    /// Bermuda Stock Exchange.
    bermuda: "bermuda.yaml",

    /// Colombia Stock Exchange.
    bogota: "bogota.yaml",

    /// Bratislava Stock Exchange.
    bratislava: "bratislava.yaml",

    /// Euronext Brussels.
    brussels: "brussels.yaml",

    /// Bucharest Stock Exchange.
    bucharest: "bucharest.yaml",

    /// Budapest Stock Exchange.
    budapest: "budapest.yaml",

    /// Buenos Aires Stock Exchange.
    buenos_aires: "buenos-aires.yaml",

    /// Cboe equity options.
    cboe_equity_options: "cboe-equity-options.yaml" extends new_york,

    /// Cboe Futures Exchange.
    cboe_futures: "cboe-futures.yaml",

    /// Cboe index options.
    cboe_index_options: "cboe-index-options.yaml" extends new_york,

    /// China Financial Futures Exchange, government bond futures.
    cffex_bonds: "cffex-bonds.yaml" extends shanghai,

    /// China Financial Futures Exchange, equity index futures.
    cffex: "cffex.yaml" extends shanghai,

    /// CME agriculture.
    cme_agriculture: "cme-agriculture.yaml",

    /// CME interest rates.
    cme_bonds: "cme-bonds.yaml",

    /// CME equity index.
    cme_equities: "cme-equities.yaml",

    /// CME Globex.
    cme_globex: "cme-globex.yaml",

    /// CME trade dates.
    cme_trade_dates: "cme-trade-dates.yaml",

    /// Nasdaq Copenhagen.
    copenhagen: "copenhagen.yaml",

    /// Cyprus Stock Exchange.
    cyprus: "cyprus.yaml",

    /// Dalian Commodity Exchange with night session.
    dalian_night: "dalian-night.yaml" extends shanghai_futures,

    /// Dalian Commodity Exchange, day session.
    dalian: "dalian.yaml" extends shanghai_futures,

    /// Dubai Financial Market.
    dubai: "dubai.yaml",

    /// Euronext Dublin.
    dublin: "dublin.yaml",

    /// Dusseldorf Stock Exchange.
    dusseldorf: "dusseldorf.yaml",

    /// European Energy Exchange.
    eex: "eex.yaml" extends eurex,

    /// Eurex fixed income futures.
    eurex_bonds: "eurex-bonds.yaml" extends eurex,

    /// Eurex with extended hours.
    eurex_extended: "eurex-extended.yaml" extends eurex,

    /// Eurex.
    eurex: "eurex.yaml",

    /// Foreign exchange.
    forex: "forex.yaml",

    /// Frankfurt Stock Exchange and Xetra.
    frankfurt: "frankfurt.yaml",

    /// CME Globex cryptocurrencies.
    globex_crypto: "globex-crypto.yaml",

    /// CME Globex energy and metals.
    globex_energy_and_metals: "globex-energy-and-metals.yaml",

    /// CME Globex equity index.
    globex_equities: "globex-equities.yaml",

    /// CME Globex interest rates.
    globex_fixed_income: "globex-fixed-income.yaml",

    /// CME Globex foreign exchange.
    globex_fx: "globex-fx.yaml",

    /// CME Globex grains and oilseeds.
    globex_grains: "globex-grains.yaml",

    /// CME Globex livestock.
    globex_livestock: "globex-livestock.yaml",

    /// Guangzhou Futures Exchange.
    guangzhou: "guangzhou.yaml" extends shanghai_futures,

    /// Hamburg Stock Exchange.
    hamburg: "hamburg.yaml" extends dusseldorf,

    /// Nasdaq Helsinki.
    helsinki: "helsinki.yaml",

    /// Hong Kong Stock Exchange.
    hong_kong: "hong-kong.yaml",

    /// ICE Futures US.
    ice_us: "ice-us.yaml",

    /// Investors Exchange.
    iex: "iex.yaml" extends new_york,

    /// Shanghai bonded copper futures.
    ine_copper: "ine-copper.yaml" extends shanghai_futures,

    /// Shanghai crude oil futures.
    ine_crude: "ine-crude.yaml" extends shanghai_futures,

    /// Shanghai low sulphur fuel oil and TSR 20 rubber futures.
    ine_industrials: "ine-industrials.yaml" extends shanghai_futures,

    /// Shanghai International Energy Exchange, day session.
    ine: "ine.yaml" extends shanghai_futures,

    /// Borsa Istanbul.
    istanbul: "istanbul.yaml",

    /// Indonesia Stock Exchange.
    jakarta: "jakarta.yaml",

    /// Johannesburg Stock Exchange.
    johannesburg: "johannesburg.yaml",

    /// Pakistan Stock Exchange.
    karachi: "karachi.yaml",

    /// Bursa Malaysia.
    kuala_lumpur: "kuala-lumpur.yaml",

    /// Lima Stock Exchange.
    lima: "lima.yaml",

    /// Euronext Lisbon.
    lisbon: "lisbon.yaml",

    /// Ljubljana Stock Exchange.
    ljubljana: "ljubljana.yaml",

    /// London Stock Exchange.
    london: "london.yaml",

    /// Luxembourg Stock Exchange.
    luxembourg: "luxembourg.yaml",

    /// Madrid Stock Exchange.
    madrid: "madrid.yaml",

    /// Philippine Stock Exchange.
    manila: "manila.yaml",

    /// Mexican Stock Exchange.
    mexico_city: "mexico-city.yaml",

    /// Euronext Milan.
    milan: "milan.yaml",

    /// Moscow Exchange.
    moscow: "moscow.yaml",

    /// BSE India.
    mumbai_bse: "mumbai-bse.yaml",

    /// National Stock Exchange of India.
    mumbai_nse: "mumbai-nse.yaml",

    /// Nasdaq with overnight trading.
    nasdaq_overnight: "nasdaq-overnight.yaml" extends new_york,

    /// New York Stock Exchange and Nasdaq.
    new_york: "new-york.yaml",

    /// NYSE Arca.
    nyse_arca: "nyse-arca.yaml" extends new_york,

    /// Euronext Oslo.
    oslo: "oslo.yaml",

    /// Euronext Paris.
    paris: "paris.yaml",

    /// Prague Stock Exchange.
    prague: "prague.yaml",

    /// Nasdaq Iceland.
    reykjavik: "reykjavik.yaml",

    /// Nasdaq Riga.
    riga: "riga.yaml",

    /// Saudi Exchange.
    riyadh: "riyadh.yaml",

    /// Santiago Stock Exchange.
    santiago: "santiago.yaml",

    /// B3.
    sao_paulo: "sao-paulo.yaml",

    /// Korea Exchange.
    seoul: "seoul.yaml",

    /// Shanghai base metal futures.
    shanghai_base_metals: "shanghai-base-metals.yaml" extends shanghai_futures,

    /// Shanghai Futures Exchange, day session.
    shanghai_futures: "shanghai-futures.yaml" extends shanghai,

    /// Shanghai industrial futures.
    shanghai_industrials: "shanghai-industrials.yaml" extends shanghai_futures,

    /// Shanghai precious metal futures.
    shanghai_precious_metals: "shanghai-precious-metals.yaml" extends shanghai_futures,

    /// Shanghai Stock Exchange.
    shanghai: "shanghai.yaml",

    /// SIFMA Japan bond market.
    sifma_japan: "sifma-japan.yaml",

    /// SIFMA UK bond market.
    sifma_uk: "sifma-uk.yaml",

    /// SIFMA US bond market.
    sifma_us: "sifma-us.yaml",

    /// Singapore Exchange.
    singapore: "singapore.yaml",

    /// Nasdaq Stockholm.
    stockholm: "stockholm.yaml",

    /// Stuttgart Stock Exchange.
    stuttgart: "stuttgart.yaml" extends eurex,

    /// Australian Securities Exchange.
    sydney: "sydney.yaml",

    /// Taiwan Futures Exchange, day session.
    taifex_day: "taifex-day.yaml" extends taipei,

    /// Taiwan Futures Exchange.
    taifex: "taifex.yaml" extends taipei,

    /// Taiwan Stock Exchange.
    taipei: "taipei.yaml",

    /// Nasdaq Tallinn.
    tallinn: "tallinn.yaml",

    /// Tel Aviv Stock Exchange.
    tel_aviv: "tel-aviv.yaml",

    /// Tokyo Stock Exchange.
    tokyo: "tokyo.yaml",

    /// Toronto Stock Exchange.
    toronto: "toronto.yaml",

    /// US futures.
    us_futures: "us-futures.yaml",

    /// Vienna Stock Exchange.
    vienna: "vienna.yaml",

    /// Nasdaq Vilnius.
    vilnius: "vilnius.yaml",

    /// Warsaw Stock Exchange.
    warsaw: "warsaw.yaml",

    /// Every weekday, all day.
    weekdays: "weekdays.yaml",

    /// New Zealand Exchange.
    wellington: "wellington.yaml",

    /// Zagreb Stock Exchange.
    zagreb: "zagreb.yaml",

    /// Zhengzhou Commodity Exchange with night session.
    zhengzhou_night: "zhengzhou-night.yaml" extends shanghai_futures,

    /// Zhengzhou Commodity Exchange, day session.
    zhengzhou: "zhengzhou.yaml" extends shanghai_futures,

    /// SIX Swiss Exchange.
    zurich: "zurich.yaml",
}
