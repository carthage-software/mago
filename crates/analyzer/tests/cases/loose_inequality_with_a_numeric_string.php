<?php

declare(strict_types=1);

/** @param 'x' $s */
function takes_x(string $s): void
{
}

/** @param '01'|'1'|'x' $a */
function switch_default(string $a): void
{
    switch ($a) {
        case '1':
            break;
        default:
            takes_x($a);
    }
}

/** @param '01'|'1'|'x' $a */
function else_of_loose_equality(string $a): void
{
    if ($a == '1') {
        return;
    }

    takes_x($a);
}

/** @param '1.0'|' 1'|'x' $a */
function loose_inequality(string $a): void
{
    if ($a != '1') {
        takes_x($a);
    }
}

/** @param '01'|'1'|'x' $a */
function strict_inequality_keeps_the_other_spelling(string $a): void
{
    if ($a !== '1') {
        // @mago-expect analysis:possibly-invalid-argument
        takes_x($a);
    }
}
