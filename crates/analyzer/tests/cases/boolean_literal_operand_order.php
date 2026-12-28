<?php

declare(strict_types=1);

function false_on_the_right(bool $flag): int
{
    if ($flag === true) {
        return 1;
    } elseif ($flag === false) { // @mago-expect analysis:redundant-comparison,redundant-condition
        return 2;
    } else { // @mago-expect analysis:unreachable-else-clause
        return 3;
    }
}

function false_on_the_left(bool $flag): int
{
    if (true === $flag) {
        return 1;
    } elseif (false === $flag) { // @mago-expect analysis:redundant-comparison,redundant-condition
        return 2;
    } else { // @mago-expect analysis:unreachable-else-clause
        return 3;
    }
}

function repeated_on_the_right(bool $flag): int
{
    if ($flag !== true) {
        return 1;
    } elseif ($flag !== true) { // @mago-expect analysis:redundant-comparison,impossible-condition,paradoxical-condition
        return 2;
    }

    return 3;
}

function repeated_on_the_left(bool $flag): int
{
    if (true !== $flag) {
        return 1;
    } elseif (true !== $flag) { // @mago-expect analysis:redundant-comparison,impossible-condition,paradoxical-condition
        return 2;
    }

    return 3;
}

function always_false_on_the_right(false $flag): string
{
    if ($flag === true) { // @mago-expect analysis:redundant-comparison,impossible-condition
        return $flag; // @mago-expect analysis:never-return
    }

    return 'a';
}

function always_false_on_the_left(false $flag): string
{
    if (true === $flag) { // @mago-expect analysis:redundant-comparison,impossible-condition
        return $flag; // @mago-expect analysis:never-return
    }

    return 'a';
}
