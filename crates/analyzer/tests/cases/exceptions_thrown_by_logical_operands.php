<?php

declare(strict_types=1);

final class CheckFailure extends Exception {}

/**
 * @throws CheckFailure
 */
function check(): bool
{
    if (rand(0, 1)) {
        throw new CheckFailure();
    }

    return true;
}

function right_of_and(bool $flag): bool
{
    // @mago-expect analysis:unhandled-thrown-type
    return $flag && check();
}

function left_of_and(bool $flag): bool
{
    // @mago-expect analysis:unhandled-thrown-type
    return check() && $flag;
}

function right_of_or(bool $flag): bool
{
    // @mago-expect analysis:unhandled-thrown-type
    return $flag || check();
}

function throw_after_or(bool $flag): void
{
    // @mago-expect analysis:unhandled-thrown-type
    $flag || throw new CheckFailure();
}

function in_an_if(bool $flag): void
{
    // @mago-expect analysis:unhandled-thrown-type
    if ($flag && check()) {
        echo 'yes';
    }
}

function in_an_elseif(bool $flag, bool $other): void
{
    if ($flag) {
        echo 'first';
    // @mago-expect analysis:unhandled-thrown-type
    } elseif ($other && check()) {
        echo 'second';
    }
}

function in_a_while(bool $flag): void
{
    // @mago-expect analysis:unhandled-thrown-type
    while ($flag && check()) {
        echo 'again';
    }
}

function in_a_for_step(int $count): void
{
    // @mago-expect analysis:unhandled-thrown-type
    for (; $count < 3; check()) {
        echo 'again';
    }
}

/**
 * @throws CheckFailure
 */
function declared(bool $flag): bool
{
    return $flag && check();
}

function caught(bool $flag): bool
{
    try {
        return $flag && check();
    } catch (CheckFailure) {
        return false;
    }
}
