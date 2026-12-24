<?php

declare(strict_types=1);

function close_after_try_try_unset(): void
{
    try {
        $fp = 1;
        unset($fp);
    } finally {
        if (isset($fp)) {
            echo $fp;
        }
    }
}
function close_after_catch_try_unset(): void
{
    try {
        $fp = 1;
        unset($fp);
    } catch (Exception) {
        if (isset($fp)) {
            echo $fp;
        }
    }
}
function read_in_finally_try_unset(): void
{
    try {
        $fp = 1;
        unset($fp);
    } finally {
        // @mago-expect analysis:possibly-undefined-variable
        echo $fp;
    }
}
