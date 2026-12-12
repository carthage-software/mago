<?php

declare(strict_types=1);

function finally_runs_before_break(bool $more): string
{
    $value = 'start';
    while ($more) {
        try {
            $value = 2;
            break;
        } finally {
            $value = 'done';
        }
    }

    return $value;
}

/**
 * @param list<int> $items
 */
function finally_runs_before_continue(array $items): string
{
    $value = 'start';
    foreach ($items as $_) {
        try {
            $value = 2;
            continue;
        } finally {
            $value = 'done';
        }
    }

    return $value;
}

function finally_runs_before_break_in_catch(bool $more): string
{
    $value = 'start';
    while ($more) {
        try {
            throw new RuntimeException();
        } catch (RuntimeException) {
            $value = 2;
            break;
        } finally {
            $value = 'done';
        }
    }

    return $value;
}

function finally_runs_before_break_out_of_two_loops(bool $more): string
{
    $value = 'start';
    while ($more) {
        while ($more) {
            try {
                $value = 2;
                break 2;
            } finally {
                $value = 'done';
            }
        }
    }

    return $value;
}

function finally_runs_before_break_out_of_switch(int $key): string
{
    $value = 'start';
    switch ($key) {
        case 1:
            try {
                $value = 2;
                break;
            } finally {
                $value = 'done';
            }
    }

    return $value;
}

function finally_blocks_run_before_break_from_inside_out(bool $more): string
{
    $value = 'start';
    while ($more) {
        try {
            try {
                $value = 2;
                break;
            } finally {
                $value = 3;
            }
        } finally {
            $value = 'done';
        }
    }

    return $value;
}

function normal_completion_keeps_its_own_values(bool $more, bool $stop): string
{
    $value = 'start';
    while ($more) {
        try {
            if ($stop) {
                $value = 2;
                break;
            }
        } finally {
            echo 'cleanup';
        }

        return $value;
    }

    return 'none';
}

function finally_sees_the_value_at_a_nested_break(bool $more, bool $stop): int
{
    $value = 'start';
    $seen = 'none';
    while ($more) {
        try {
            if ($stop) {
                $value = 2;
                break;
            }
        } finally {
            $seen = $value;
        }
    }

    return is_int($seen) ? $seen : 0;
}

function finally_unset_reaches_break(): string
{
    while (true) {
        try {
            $value = 'set';
            break;
        } finally {
            unset($value);
        }
    }

    return $value ?? 'unset';
}

function break_inside_try_does_not_run_finally_first(bool $more): string
{
    $value = 'start';
    try {
        while ($more) {
            $value = 'loop';
            break;
        }
    } finally {
        $value .= '!';
    }

    return $value;
}
