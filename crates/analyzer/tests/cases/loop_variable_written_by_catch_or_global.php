<?php

declare(strict_types=1);

/**
 * @throws Exception
 */
function loop_variable_written_by_catch_run(): void
{
    if (rand(0, 1)) {
        throw new Exception();
    }
}

function loop_variable_written_by_catch(): void
{
    $last = null;
    while (rand(0, 1)) {
        if ($last !== null) {
            echo 'failed before';
        }

        try {
            loop_variable_written_by_catch_run();
        } catch (Exception $last) {
        }
    }
}

function loop_variable_written_by_global(): void
{
    $value = null;
    while (rand(0, 1)) {
        if ($value !== null) {
            echo 'set';
        }

        global $value;
    }
}
