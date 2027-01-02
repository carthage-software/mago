<?php

declare(strict_types=1);

function loop_never_stop(): never
{
    exit();
}

function loop_never_body(): int
{
    foreach ([1, 2] as $_) {
        loop_never_stop();
    }
}

function loop_never_rest_of_the_body(): int
{
    foreach ([1, 2] as $_) {
        loop_never_stop();

        echo 'dead'; // @mago-expect analysis:unevaluated-code
    }
}

function loop_never_value_target(): int
{
    $a = [];
    foreach ([1, 2] as $a[loop_never_stop()]) {
        echo 'dead'; // @mago-expect analysis:unevaluated-code
    }
}

function loop_never_key_target(): int
{
    $a = [];
    foreach ([1, 2] as $a[loop_never_stop()] => $_) {
        echo 'dead'; // @mago-expect analysis:unevaluated-code
    }
}

/** @param list<int> $list */
function loop_never_target_of_a_possibly_empty_list(array $list): int
{
    $a = [];
    foreach ($list as $a[loop_never_stop()]) {
        echo 'dead'; // @mago-expect analysis:unevaluated-code
    }

    return 1;
}

function loop_never_after_a_break(): int
{
    foreach ([1, 2] as $_) {
        if (rand(0, 1) === 1) {
            break;
        }

        loop_never_stop();
    }

    return 1;
}

function loop_never_after_a_continue(): int
{
    foreach ([1, 2] as $_) {
        if (rand(0, 1) === 1) {
            continue;
        }

        loop_never_stop();
    }

    return 1;
}

/** @param list<int> $list */
function loop_never_in_a_branch(array $list): int
{
    $last = 0;
    foreach ($list as $item) {
        $last = $item > 0 ? $item : loop_never_stop();
    }

    return $last;
}
