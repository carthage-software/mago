<?php

declare(strict_types=1);

/** @param list<string> $xs */
function isset_counter(array $xs): int
{
    foreach ($xs as $_) {
        $i = isset($i) ? $i + 1 : 0;
    }

    $i ??= -1;

    return $i === 3 ? 3 : $i;
}

/** @param list<string> $xs */
function coalesce_counter(array $xs): int
{
    foreach ($xs as $_) {
        $n = ($n ?? 0) + 1;
    }

    $n ??= 0;

    return $n === 5 ? 5 : $n;
}

/** @param list<string> $xs */
function branch_counter(array $xs): int
{
    foreach ($xs as $_) {
        if (isset($n)) {
            $n = $n + 1;
        } else {
            $n = 1;
        }

        if ($n === 4) {
            return 4;
        }
    }

    return $n ?? 0;
}

function do_while_builder(): string
{
    do {
        $s = ($s ?? '') . 'x';
    } while (strlen($s) < 5);

    return $s;
}

function do_while_counter(): int
{
    do {
        $n = isset($n) ? $n + 1 : 0;
    } while ($n < 5);

    return $n;
}

function do_while_isset_builder(): string
{
    do {
        $s = isset($s) ? $s . 'x' : 'x';
    } while (strlen($s) < 5);

    return $s;
}
