<?php

declare(strict_types=1);

/**
 * @param 'cba' $a
 * @param '6162' $b
 * @param '101' $c
 * @param 'ff' $d
 * @param '10' $e
 * @param 'bc' $f
 * @param 'ef' $g
 * @param '' $h
 * @param 'abab' $i
 * @param 'Abc' $j
 * @param 'aBC' $k
 * @param 3.0 $l
 */
function folded_takes(
    string $a,
    string $b,
    string $c,
    string $d,
    string $e,
    string $f,
    string $g,
    string $h,
    string $i,
    string $j,
    string $k,
    float $l,
): void {
    echo $a . $b . $c . $d . $e . $f . $g . $h . $i . $j . $k . $l;
}

function folded_calls(): void
{
    folded_takes(
        strrev('abc'),
        bin2hex('ab'),
        decbin(5),
        dechex(255),
        decoct(8),
        substr('abcdef', 1, 2),
        substr('abcdef', -2),
        substr('abc', 5),
        str_repeat('ab', 2),
        ucfirst('abc'),
        lcfirst('ABC'),
        sqrt(9),
    );
}

function folded_skips_path(): bool
{
    return substr(__DIR__, -8, 1) !== 'C' && strrev(__FILE__) !== 'x';
}
