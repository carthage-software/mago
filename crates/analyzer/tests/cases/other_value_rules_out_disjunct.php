<?php

declare(strict_types=1);

enum OtherValueRulesOutDisjunct
{
    case First;
    case Second;
}

function other_string_rules_out_disjunct(string $kind, ?DateTimeImmutable $date): DateTimeImmutable
{
    if ($kind === 'x' || $date) {
        if ($kind === 'y') {
            return $date;
        }
    }

    return new DateTimeImmutable();
}

function other_int_rules_out_disjunct(int $kind, ?DateTimeImmutable $date): DateTimeImmutable
{
    if ($kind === 1 || $date !== null) {
        if ($kind === 2) {
            return $date;
        }
    }

    return new DateTimeImmutable();
}

function other_case_rules_out_disjunct(OtherValueRulesOutDisjunct $kind, ?DateTimeImmutable $date): DateTimeImmutable
{
    if ($kind === OtherValueRulesOutDisjunct::First || $date !== null) {
        if ($kind === OtherValueRulesOutDisjunct::Second) {
            return $date;
        }
    }

    return new DateTimeImmutable();
}

function same_value_keeps_disjunct(string $kind, ?DateTimeImmutable $date): DateTimeImmutable
{
    if ($kind === 'x' || $date) {
        if ($kind === 'x') {
            // @mago-expect analysis:nullable-return-statement,invalid-return-statement
            return $date;
        }
    }

    return new DateTimeImmutable();
}
