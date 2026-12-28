<?php

declare(strict_types=1);

final class DoWhileFalseRunsOnce
{
    public function foo(): void {}
}

function do_while_false_runs_once(): void
{
    $a = new DoWhileFalseRunsOnce();
    do {
        $a->foo();
        $a = null;
    } while (false);
}

/**
 * @param 1 $_i
 */
function do_while_false_runs_once_take(int $_i): void {}

function do_while_zero_runs_once(): void
{
    $i = 0;
    do {
        $i++;
        do_while_false_runs_once_take($i);
    } while (0);
}

function do_while_false_left_by_break(bool $c): int
{
    $i = 0;
    do {
        if ($c) {
            $i = 1;
            break;
        }

        $i = 2;
    } while (false);

    return $i;
}

function do_while_true_still_loops(): void
{
    $a = new DoWhileFalseRunsOnce();
    do {
        // @mago-expect analysis:possible-method-access-on-null
        $a->foo();
        $a = null;
    } while (rand(0, 1));
}

function do_while_constant_false_runs_once(): void
{
    $a = new DoWhileFalseRunsOnce();
    do {
        $a->foo();
        $a = null;
        // @mago-expect analysis:redundant-logical-operation
    } while ((false || true) && false);
}

function do_while_constant_zero_runs_once(): void
{
    $a = new DoWhileFalseRunsOnce();
    do {
        $a->foo();
        $a = null;
    } while (2 * 2 - 4);
}

function do_while_constant_not_true_runs_once(): void
{
    $a = new DoWhileFalseRunsOnce();
    do {
        $a->foo();
        $a = null;
    } while (!true);
}

function do_while_constant_comparison_false_runs_once(): void
{
    $a = new DoWhileFalseRunsOnce();
    do {
        $a->foo();
        $a = null;
    } while (1 === 2);
}

function do_while_constant_falsy_literals_run_once(): void
{
    $a = new DoWhileFalseRunsOnce();
    do {
        $a->foo();
        $a = null;
    } while (0.0);

    $b = new DoWhileFalseRunsOnce();
    do {
        $b->foo();
        $b = null;
    } while ('0');

    $c = new DoWhileFalseRunsOnce();
    do {
        $c->foo();
        $c = null;
    } while ([]);
}

function do_while_empty_array_not_identical_false_still_loops(): void
{
    $a = new DoWhileFalseRunsOnce();
    do {
        // @mago-expect analysis:possible-method-access-on-null
        $a->foo();
        $a = null;
    } while ([] !== false);
}

function do_while_unary_plus_empty_array_still_loops(): void
{
    $a = new DoWhileFalseRunsOnce();
    do {
        // @mago-expect analysis:possible-method-access-on-null
        $a->foo();
        $a = null;
    } while (+[]);
}

function do_while_legacy_empty_array_runs_once(): void
{
    $a = new DoWhileFalseRunsOnce();
    do {
        $a->foo();
        $a = null;
    } while (array());
}
