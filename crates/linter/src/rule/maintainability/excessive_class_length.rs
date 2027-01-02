use indoc::indoc;
use mago_allocator::Arena;
use schemars::JsonSchema;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule::utils::misc::count_code_lines;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

const DEFAULT_THRESHOLD: u32 = 500;

#[derive(Debug, Clone)]
pub struct ExcessiveClassLengthRule {
    meta: &'static RuleMeta,
    cfg: ExcessiveClassLengthConfig,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, JsonSchema)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, rename_all = "kebab-case", deny_unknown_fields))]
pub struct ExcessiveClassLengthConfig {
    pub level: Level,
    pub threshold: u32,
    /// Count only lines that contain code, ignoring blank lines and comment-only lines.
    ///
    /// Default: `false` (every line from the declaration to the closing brace is counted).
    pub count_only_code_lines: bool,
}

impl Default for ExcessiveClassLengthConfig {
    fn default() -> Self {
        Self { level: Level::Warning, threshold: DEFAULT_THRESHOLD, count_only_code_lines: false }
    }
}

impl Config for ExcessiveClassLengthConfig {
    fn level(&self) -> Level {
        self.level
    }

    fn default_enabled() -> bool {
        false
    }
}

impl LintRule for ExcessiveClassLengthRule {
    type Config = ExcessiveClassLengthConfig;

    fn meta() -> &'static RuleMeta {
        const META: RuleMeta = RuleMeta {
            name: "Excessive Class Length",
            code: "excessive-class-length",
            description: indoc! {r"
                Detects classes, traits, enums, interfaces and anonymous classes that span more lines than a configurable threshold.
            "},
            good_example: indoc! {r"
                <?php

                class Greeter {
                    public function greet(string $name): string {
                        return 'Hello, ' . $name;
                    }
                }
            "},
            bad_example: indoc! {r"
                <?php

                class Registry {
                    public const C1 = 1;
                    public const C2 = 2;
                    public const C3 = 3;
                    public const C4 = 4;
                    public const C5 = 5;
                    public const C6 = 6;
                    public const C7 = 7;
                    public const C8 = 8;
                    public const C9 = 9;
                    public const C10 = 10;
                    public const C11 = 11;
                    public const C12 = 12;
                    public const C13 = 13;
                    public const C14 = 14;
                    public const C15 = 15;
                    public const C16 = 16;
                    public const C17 = 17;
                    public const C18 = 18;
                    public const C19 = 19;
                    public const C20 = 20;
                    public const C21 = 21;
                    public const C22 = 22;
                    public const C23 = 23;
                    public const C24 = 24;
                    public const C25 = 25;
                    public const C26 = 26;
                    public const C27 = 27;
                    public const C28 = 28;
                    public const C29 = 29;
                    public const C30 = 30;
                    public const C31 = 31;
                    public const C32 = 32;
                    public const C33 = 33;
                    public const C34 = 34;
                    public const C35 = 35;
                    public const C36 = 36;
                    public const C37 = 37;
                    public const C38 = 38;
                    public const C39 = 39;
                    public const C40 = 40;
                    public const C41 = 41;
                    public const C42 = 42;
                    public const C43 = 43;
                    public const C44 = 44;
                    public const C45 = 45;
                    public const C46 = 46;
                    public const C47 = 47;
                    public const C48 = 48;
                    public const C49 = 49;
                    public const C50 = 50;
                    public const C51 = 51;
                    public const C52 = 52;
                    public const C53 = 53;
                    public const C54 = 54;
                    public const C55 = 55;
                    public const C56 = 56;
                    public const C57 = 57;
                    public const C58 = 58;
                    public const C59 = 59;
                    public const C60 = 60;
                    public const C61 = 61;
                    public const C62 = 62;
                    public const C63 = 63;
                    public const C64 = 64;
                    public const C65 = 65;
                    public const C66 = 66;
                    public const C67 = 67;
                    public const C68 = 68;
                    public const C69 = 69;
                    public const C70 = 70;
                    public const C71 = 71;
                    public const C72 = 72;
                    public const C73 = 73;
                    public const C74 = 74;
                    public const C75 = 75;
                    public const C76 = 76;
                    public const C77 = 77;
                    public const C78 = 78;
                    public const C79 = 79;
                    public const C80 = 80;
                    public const C81 = 81;
                    public const C82 = 82;
                    public const C83 = 83;
                    public const C84 = 84;
                    public const C85 = 85;
                    public const C86 = 86;
                    public const C87 = 87;
                    public const C88 = 88;
                    public const C89 = 89;
                    public const C90 = 90;
                    public const C91 = 91;
                    public const C92 = 92;
                    public const C93 = 93;
                    public const C94 = 94;
                    public const C95 = 95;
                    public const C96 = 96;
                    public const C97 = 97;
                    public const C98 = 98;
                    public const C99 = 99;
                    public const C100 = 100;
                    public const C101 = 101;
                    public const C102 = 102;
                    public const C103 = 103;
                    public const C104 = 104;
                    public const C105 = 105;
                    public const C106 = 106;
                    public const C107 = 107;
                    public const C108 = 108;
                    public const C109 = 109;
                    public const C110 = 110;
                    public const C111 = 111;
                    public const C112 = 112;
                    public const C113 = 113;
                    public const C114 = 114;
                    public const C115 = 115;
                    public const C116 = 116;
                    public const C117 = 117;
                    public const C118 = 118;
                    public const C119 = 119;
                    public const C120 = 120;
                    public const C121 = 121;
                    public const C122 = 122;
                    public const C123 = 123;
                    public const C124 = 124;
                    public const C125 = 125;
                    public const C126 = 126;
                    public const C127 = 127;
                    public const C128 = 128;
                    public const C129 = 129;
                    public const C130 = 130;
                    public const C131 = 131;
                    public const C132 = 132;
                    public const C133 = 133;
                    public const C134 = 134;
                    public const C135 = 135;
                    public const C136 = 136;
                    public const C137 = 137;
                    public const C138 = 138;
                    public const C139 = 139;
                    public const C140 = 140;
                    public const C141 = 141;
                    public const C142 = 142;
                    public const C143 = 143;
                    public const C144 = 144;
                    public const C145 = 145;
                    public const C146 = 146;
                    public const C147 = 147;
                    public const C148 = 148;
                    public const C149 = 149;
                    public const C150 = 150;
                    public const C151 = 151;
                    public const C152 = 152;
                    public const C153 = 153;
                    public const C154 = 154;
                    public const C155 = 155;
                    public const C156 = 156;
                    public const C157 = 157;
                    public const C158 = 158;
                    public const C159 = 159;
                    public const C160 = 160;
                    public const C161 = 161;
                    public const C162 = 162;
                    public const C163 = 163;
                    public const C164 = 164;
                    public const C165 = 165;
                    public const C166 = 166;
                    public const C167 = 167;
                    public const C168 = 168;
                    public const C169 = 169;
                    public const C170 = 170;
                    public const C171 = 171;
                    public const C172 = 172;
                    public const C173 = 173;
                    public const C174 = 174;
                    public const C175 = 175;
                    public const C176 = 176;
                    public const C177 = 177;
                    public const C178 = 178;
                    public const C179 = 179;
                    public const C180 = 180;
                    public const C181 = 181;
                    public const C182 = 182;
                    public const C183 = 183;
                    public const C184 = 184;
                    public const C185 = 185;
                    public const C186 = 186;
                    public const C187 = 187;
                    public const C188 = 188;
                    public const C189 = 189;
                    public const C190 = 190;
                    public const C191 = 191;
                    public const C192 = 192;
                    public const C193 = 193;
                    public const C194 = 194;
                    public const C195 = 195;
                    public const C196 = 196;
                    public const C197 = 197;
                    public const C198 = 198;
                    public const C199 = 199;
                    public const C200 = 200;
                    public const C201 = 201;
                    public const C202 = 202;
                    public const C203 = 203;
                    public const C204 = 204;
                    public const C205 = 205;
                    public const C206 = 206;
                    public const C207 = 207;
                    public const C208 = 208;
                    public const C209 = 209;
                    public const C210 = 210;
                    public const C211 = 211;
                    public const C212 = 212;
                    public const C213 = 213;
                    public const C214 = 214;
                    public const C215 = 215;
                    public const C216 = 216;
                    public const C217 = 217;
                    public const C218 = 218;
                    public const C219 = 219;
                    public const C220 = 220;
                    public const C221 = 221;
                    public const C222 = 222;
                    public const C223 = 223;
                    public const C224 = 224;
                    public const C225 = 225;
                    public const C226 = 226;
                    public const C227 = 227;
                    public const C228 = 228;
                    public const C229 = 229;
                    public const C230 = 230;
                    public const C231 = 231;
                    public const C232 = 232;
                    public const C233 = 233;
                    public const C234 = 234;
                    public const C235 = 235;
                    public const C236 = 236;
                    public const C237 = 237;
                    public const C238 = 238;
                    public const C239 = 239;
                    public const C240 = 240;
                    public const C241 = 241;
                    public const C242 = 242;
                    public const C243 = 243;
                    public const C244 = 244;
                    public const C245 = 245;
                    public const C246 = 246;
                    public const C247 = 247;
                    public const C248 = 248;
                    public const C249 = 249;
                    public const C250 = 250;
                    public const C251 = 251;
                    public const C252 = 252;
                    public const C253 = 253;
                    public const C254 = 254;
                    public const C255 = 255;
                    public const C256 = 256;
                    public const C257 = 257;
                    public const C258 = 258;
                    public const C259 = 259;
                    public const C260 = 260;
                    public const C261 = 261;
                    public const C262 = 262;
                    public const C263 = 263;
                    public const C264 = 264;
                    public const C265 = 265;
                    public const C266 = 266;
                    public const C267 = 267;
                    public const C268 = 268;
                    public const C269 = 269;
                    public const C270 = 270;
                    public const C271 = 271;
                    public const C272 = 272;
                    public const C273 = 273;
                    public const C274 = 274;
                    public const C275 = 275;
                    public const C276 = 276;
                    public const C277 = 277;
                    public const C278 = 278;
                    public const C279 = 279;
                    public const C280 = 280;
                    public const C281 = 281;
                    public const C282 = 282;
                    public const C283 = 283;
                    public const C284 = 284;
                    public const C285 = 285;
                    public const C286 = 286;
                    public const C287 = 287;
                    public const C288 = 288;
                    public const C289 = 289;
                    public const C290 = 290;
                    public const C291 = 291;
                    public const C292 = 292;
                    public const C293 = 293;
                    public const C294 = 294;
                    public const C295 = 295;
                    public const C296 = 296;
                    public const C297 = 297;
                    public const C298 = 298;
                    public const C299 = 299;
                    public const C300 = 300;
                    public const C301 = 301;
                    public const C302 = 302;
                    public const C303 = 303;
                    public const C304 = 304;
                    public const C305 = 305;
                    public const C306 = 306;
                    public const C307 = 307;
                    public const C308 = 308;
                    public const C309 = 309;
                    public const C310 = 310;
                    public const C311 = 311;
                    public const C312 = 312;
                    public const C313 = 313;
                    public const C314 = 314;
                    public const C315 = 315;
                    public const C316 = 316;
                    public const C317 = 317;
                    public const C318 = 318;
                    public const C319 = 319;
                    public const C320 = 320;
                    public const C321 = 321;
                    public const C322 = 322;
                    public const C323 = 323;
                    public const C324 = 324;
                    public const C325 = 325;
                    public const C326 = 326;
                    public const C327 = 327;
                    public const C328 = 328;
                    public const C329 = 329;
                    public const C330 = 330;
                    public const C331 = 331;
                    public const C332 = 332;
                    public const C333 = 333;
                    public const C334 = 334;
                    public const C335 = 335;
                    public const C336 = 336;
                    public const C337 = 337;
                    public const C338 = 338;
                    public const C339 = 339;
                    public const C340 = 340;
                    public const C341 = 341;
                    public const C342 = 342;
                    public const C343 = 343;
                    public const C344 = 344;
                    public const C345 = 345;
                    public const C346 = 346;
                    public const C347 = 347;
                    public const C348 = 348;
                    public const C349 = 349;
                    public const C350 = 350;
                    public const C351 = 351;
                    public const C352 = 352;
                    public const C353 = 353;
                    public const C354 = 354;
                    public const C355 = 355;
                    public const C356 = 356;
                    public const C357 = 357;
                    public const C358 = 358;
                    public const C359 = 359;
                    public const C360 = 360;
                    public const C361 = 361;
                    public const C362 = 362;
                    public const C363 = 363;
                    public const C364 = 364;
                    public const C365 = 365;
                    public const C366 = 366;
                    public const C367 = 367;
                    public const C368 = 368;
                    public const C369 = 369;
                    public const C370 = 370;
                    public const C371 = 371;
                    public const C372 = 372;
                    public const C373 = 373;
                    public const C374 = 374;
                    public const C375 = 375;
                    public const C376 = 376;
                    public const C377 = 377;
                    public const C378 = 378;
                    public const C379 = 379;
                    public const C380 = 380;
                    public const C381 = 381;
                    public const C382 = 382;
                    public const C383 = 383;
                    public const C384 = 384;
                    public const C385 = 385;
                    public const C386 = 386;
                    public const C387 = 387;
                    public const C388 = 388;
                    public const C389 = 389;
                    public const C390 = 390;
                    public const C391 = 391;
                    public const C392 = 392;
                    public const C393 = 393;
                    public const C394 = 394;
                    public const C395 = 395;
                    public const C396 = 396;
                    public const C397 = 397;
                    public const C398 = 398;
                    public const C399 = 399;
                    public const C400 = 400;
                    public const C401 = 401;
                    public const C402 = 402;
                    public const C403 = 403;
                    public const C404 = 404;
                    public const C405 = 405;
                    public const C406 = 406;
                    public const C407 = 407;
                    public const C408 = 408;
                    public const C409 = 409;
                    public const C410 = 410;
                    public const C411 = 411;
                    public const C412 = 412;
                    public const C413 = 413;
                    public const C414 = 414;
                    public const C415 = 415;
                    public const C416 = 416;
                    public const C417 = 417;
                    public const C418 = 418;
                    public const C419 = 419;
                    public const C420 = 420;
                    public const C421 = 421;
                    public const C422 = 422;
                    public const C423 = 423;
                    public const C424 = 424;
                    public const C425 = 425;
                    public const C426 = 426;
                    public const C427 = 427;
                    public const C428 = 428;
                    public const C429 = 429;
                    public const C430 = 430;
                    public const C431 = 431;
                    public const C432 = 432;
                    public const C433 = 433;
                    public const C434 = 434;
                    public const C435 = 435;
                    public const C436 = 436;
                    public const C437 = 437;
                    public const C438 = 438;
                    public const C439 = 439;
                    public const C440 = 440;
                    public const C441 = 441;
                    public const C442 = 442;
                    public const C443 = 443;
                    public const C444 = 444;
                    public const C445 = 445;
                    public const C446 = 446;
                    public const C447 = 447;
                    public const C448 = 448;
                    public const C449 = 449;
                    public const C450 = 450;
                    public const C451 = 451;
                    public const C452 = 452;
                    public const C453 = 453;
                    public const C454 = 454;
                    public const C455 = 455;
                    public const C456 = 456;
                    public const C457 = 457;
                    public const C458 = 458;
                    public const C459 = 459;
                    public const C460 = 460;
                    public const C461 = 461;
                    public const C462 = 462;
                    public const C463 = 463;
                    public const C464 = 464;
                    public const C465 = 465;
                    public const C466 = 466;
                    public const C467 = 467;
                    public const C468 = 468;
                    public const C469 = 469;
                    public const C470 = 470;
                    public const C471 = 471;
                    public const C472 = 472;
                    public const C473 = 473;
                    public const C474 = 474;
                    public const C475 = 475;
                    public const C476 = 476;
                    public const C477 = 477;
                    public const C478 = 478;
                    public const C479 = 479;
                    public const C480 = 480;
                    public const C481 = 481;
                    public const C482 = 482;
                    public const C483 = 483;
                    public const C484 = 484;
                    public const C485 = 485;
                    public const C486 = 486;
                    public const C487 = 487;
                    public const C488 = 488;
                    public const C489 = 489;
                    public const C490 = 490;
                    public const C491 = 491;
                    public const C492 = 492;
                    public const C493 = 493;
                    public const C494 = 494;
                    public const C495 = 495;
                    public const C496 = 496;
                    public const C497 = 497;
                    public const C498 = 498;
                    public const C499 = 499;
                    public const C500 = 500;
                }
            "},
            category: Category::Maintainability,
            requirements: RuleRequirements::None,
        };

        &META
    }

    fn targets() -> &'static [NodeKind] {
        const TARGETS: &[NodeKind] =
            &[NodeKind::Class, NodeKind::Trait, NodeKind::Enum, NodeKind::Interface, NodeKind::AnonymousClass];

        TARGETS
    }

    fn build(settings: &RuleSettings<ExcessiveClassLengthConfig>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let (kind, start, end) = match node {
            Node::Class(class) => {
                let start = class.modifiers.first().map_or(class.class.span(), HasSpan::span).start_offset();
                ("class", start, class.right_brace.end_offset())
            }
            Node::Trait(r#trait) => ("trait", r#trait.r#trait.start_offset(), r#trait.right_brace.end_offset()),
            Node::Enum(r#enum) => ("enum", r#enum.r#enum.start_offset(), r#enum.right_brace.end_offset()),
            Node::Interface(interface) => {
                ("interface", interface.interface.start_offset(), interface.right_brace.end_offset())
            }
            Node::AnonymousClass(class) => {
                ("anonymous class", class.new.start_offset(), class.right_brace.end_offset())
            }
            _ => return,
        };

        let lines = if self.cfg.count_only_code_lines { count_code_lines(ctx.source_file, start, end) } else { None }
            .unwrap_or_else(|| ctx.source_file.line_number(end) - ctx.source_file.line_number(start) + 1);

        if lines <= self.cfg.threshold {
            return;
        }

        let issue = Issue::new(self.cfg.level, format!("The {kind} is too long."))
            .with_code(self.meta.code)
            .with_annotation(Annotation::primary(node.span()).with_message(format!(
                "This {kind} spans {lines} lines, which exceeds the threshold of {}.",
                self.cfg.threshold
            )))
            .with_note("Large classes tend to have too many responsibilities and are harder to change safely.")
            .with_help("Split the class into smaller classes, each with a single responsibility.");

        ctx.collector.report(issue);
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::ExcessiveClassLengthRule;
    use crate::test_lint_failure;
    use crate::test_lint_success;

    test_lint_success! {
        name = class_at_threshold,
        rule = ExcessiveClassLengthRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_class_length.config.threshold = 5;
        },
        code = indoc! {r"
            <?php

            class A {
                public int $a = 1;
                public int $b = 2;
                public int $c = 3;
            }
        "}
    }

    test_lint_failure! {
        name = class_one_over_threshold,
        rule = ExcessiveClassLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_class_length.config.threshold = 5;
        },
        code = indoc! {r"
            <?php

            class A {
                public int $a = 1;
                public int $b = 2;
                public int $c = 3;
                public int $d = 4;
            }
        "}
    }

    test_lint_failure! {
        name = trait_over_threshold,
        rule = ExcessiveClassLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_class_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            trait T {
                public int $a = 1;
                public int $b = 2;
                public int $c = 3;
            }
        "}
    }

    test_lint_failure! {
        name = enum_over_threshold,
        rule = ExcessiveClassLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_class_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            enum E {
                case A;
                case B;
                case C;
            }
        "}
    }

    test_lint_failure! {
        name = interface_over_threshold,
        rule = ExcessiveClassLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_class_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            interface I {
                public function a(): void;
                public function b(): void;
                public function c(): void;
            }
        "}
    }

    test_lint_failure! {
        name = anonymous_class_over_threshold,
        rule = ExcessiveClassLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_class_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            $o = new class {
                public int $a = 1;
                public int $b = 2;
                public int $c = 3;
            };
        "}
    }

    test_lint_success! {
        name = attributes_and_docblock_are_not_counted,
        rule = ExcessiveClassLengthRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_class_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            /**
             * Docs.
             */
            #[Attr]
            final class A {
                public int $a = 1;
            }
        "}
    }

    test_lint_success! {
        name = code_only_ignores_blank_and_comment_lines,
        rule = ExcessiveClassLengthRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_class_length.config.threshold = 4;
            s.rules.excessive_class_length.config.count_only_code_lines = true;
        },
        code = indoc! {r"
            <?php

            class A {

                // first
                public int $a = 1;

                /*
                 * second
                 */
                public int $b = 2;
            }
        "}
    }

    test_lint_failure! {
        name = code_only_counts_code_lines,
        rule = ExcessiveClassLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_class_length.config.threshold = 3;
            s.rules.excessive_class_length.config.count_only_code_lines = true;
        },
        code = indoc! {r"
            <?php

            class A {
                public int $a = 1; // trailing
                public int $b = 2;
                public int $c = 3;
            }
        "}
    }
}
