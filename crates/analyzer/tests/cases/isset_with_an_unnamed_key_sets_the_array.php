<?php

declare(strict_types=1);

function via_not_empty(string $s): int
{
    if (rand(0, 1)) {
        $a = ['x' => [1]];
    }

    if (!empty($a[$s . 'x'])) {
        return count($a);
    }

    return 0;
}

function via_isset(string $s): int
{
    if (rand(0, 1)) {
        $a = ['x' => [1]];
    }

    if (isset($a[strtolower($s)])) {
        return count($a);
    }

    return 0;
}

function nested(string $s): int
{
    if (rand(0, 1)) {
        $a = ['x' => [1]];
    }

    if (isset($a['x'][strlen($s)])) {
        return count($a);
    }

    return 0;
}

function else_branch_keeps_it_possibly_undefined(string $s): int
{
    if (rand(0, 1)) {
        $a = ['x' => [1]];
    }

    if (isset($a[strtolower($s)])) {
        return 1;
    }

    // @mago-expect analysis:possibly-undefined-variable
    return count($a);
}

function after_empty_returns(string $s): int
{
    if (rand(0, 1)) {
        $a = ['x' => [1]];
    }

    if (empty($a[$s . 'x'])) {
        return 0;
    }

    return count($a);
}
