<?php

declare(strict_types=1);

final class LoadFailure extends Exception {}

/**
 * @throws LoadFailure
 */
function load_number(): int
{
    if (rand(0, 1)) {
        throw new LoadFailure();
    }

    return 1;
}

/**
 * @throws LoadFailure
 * @throws LogicException
 */
function load_number_in_range(): int
{
    if (rand(0, 1)) {
        throw new LogicException();
    }

    return load_number();
}

function defined_after_a_guard_in_the_catch(): int
{
    try {
        $x = load_number();
        load_number();
    } catch (LoadFailure) {
        if (!isset($x)) {
            return 0;
        }
    }

    return $x;
}

function caught_variable_the_try_also_sets(): void
{
    try {
        $x = null;
        load_number();
    } catch (LoadFailure $x) {
    }

    var_dump($x);
}

function global_in_the_try(): void
{
    try {
        global $x;
        load_number();
    } catch (LoadFailure) {
        $x = 1;
    }

    var_dump($x);
}

function static_in_the_try(): void
{
    try {
        static $x = 1;
        echo $x;
        load_number();
    } catch (LoadFailure) {
        $x = 2;
    }

    echo $x;
}

function set_in_both_branches_of_the_catch(bool $flag): int
{
    try {
        $x = load_number();
    } catch (LoadFailure) {
        if ($flag) {
            $x = 1;
        } else {
            $x = 2;
        }
    }

    return $x;
}

function set_in_one_branch_of_the_catch(bool $flag): void
{
    try {
        $x = load_number();
    } catch (LoadFailure) {
        if ($flag) {
            $x = 3;
        }
    }

    // @mago-expect analysis:possibly-undefined-variable
    echo $x;
}

function set_in_one_branch_of_the_try(bool $flag): void
{
    try {
        if ($flag) {
            $x = load_number();
        }
    } catch (LoadFailure) {
        return;
    }

    // @mago-expect analysis:possibly-undefined-variable
    echo $x;
}

function set_in_one_branch_of_a_try_with_finally(bool $flag): void
{
    try {
        if ($flag) {
            $x = 1;
        }
    } finally {
        echo 'done';
    }

    // @mago-expect analysis:possibly-undefined-variable
    echo $x;
}

function set_in_one_branch_of_the_try_and_of_its_finally(bool $flag, bool $other): void
{
    try {
        if ($flag) {
            $x = 1;
        }
    } finally {
        if ($other) {
            $x = 2;
        }
    }

    // @mago-expect analysis:possibly-undefined-variable
    echo $x;
}

function set_by_the_try_and_in_one_branch_of_its_finally(bool $flag): void
{
    try {
        $x = 1;
    } finally {
        if ($flag) {
            $x = 2;
        }
    }

    echo $x;
}

function missing_from_the_second_catch(bool $flag): void
{
    try {
        $x = load_number_in_range();
    } catch (LoadFailure) {
        $x = 1;
    } catch (LogicException) {
        if ($flag) {
            $x = 2;
        }
    }

    // @mago-expect analysis:possibly-undefined-variable
    echo $x;
}
