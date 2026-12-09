<?php

declare(strict_types=1);

function declare_body_defines_variables(): int
{
    declare(ticks=1) {
        $braced = 1;
    }

    declare(ticks=1):
        $colon = 2;
    enddeclare;

    return $braced + $colon;
}

function declare_body_is_checked(): void
{
    declare(ticks=1) {
        // @mago-expect analysis:undefined-variable
        // @mago-expect analysis:mixed-argument
        echo $undefined;
    }
}
