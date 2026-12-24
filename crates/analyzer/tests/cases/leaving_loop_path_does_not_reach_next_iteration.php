<?php

declare(strict_types=1);

function leaving_loop_path_does_not_reach_next_iteration_take(int $value): void
{
    echo $value;
}

/**
 * @param list<string> $items
 */
function leaving_loop_path_does_not_reach_next_iteration_return(array $items): void
{
    $value = 0;
    foreach ($items as $_item) {
        leaving_loop_path_does_not_reach_next_iteration_take($value);
        if (rand(0, 1)) {
            $value = 1;
            continue;
        }

        $value = 's';
        return;
    }
}

/**
 * @throws Exception
 */
function leaving_loop_path_does_not_reach_next_iteration_throw(): void
{
    $value = 0;
    while (rand(0, 1)) {
        leaving_loop_path_does_not_reach_next_iteration_take($value);
        if (rand(0, 1)) {
            $value = 1;
            continue;
        }

        $value = 's';
        throw new Exception();
    }
}

/**
 * @return int|string
 */
function leaving_loop_path_does_not_reach_next_iteration_break(): int|string
{
    $value = 0;
    while (rand(0, 1)) {
        leaving_loop_path_does_not_reach_next_iteration_take($value);
        if (rand(0, 1)) {
            $value = 1;
            continue;
        }

        $value = 's';
        break;
    }

    return $value;
}
