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
