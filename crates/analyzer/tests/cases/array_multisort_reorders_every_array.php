<?php

declare(strict_types=1);

function takes_int_or_string(int|string $value): void
{
    echo $value;
}

function sort_lists(int $i, int $j): void
{
    $a = ['b', $i];
    $b = ['x', $j];
    array_multisort($a, SORT_DESC, $b);
    if ($b[0] === $j) {
        echo 'moved';
    }

    takes_int_or_string($a[0]);
}

function sort_maps(int $i, int $j): void
{
    $c = ['k' => 'x', 'l' => $i];
    $d = ['k' => 'x', 3 => $j];
    array_multisort($c, $d);
    if (isset($d[0])) {
        echo 'renumbered';
    }

    takes_int_or_string($c['k'] ?? 0);
}
