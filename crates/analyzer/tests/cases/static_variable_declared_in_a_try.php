<?php

declare(strict_types=1);

function static_variable_read_in_its_try(): void
{
    try {
        static $calls = 0;
        $calls++;
        echo $calls;
    } catch (Exception) {
        echo 'failed';
    }
}
