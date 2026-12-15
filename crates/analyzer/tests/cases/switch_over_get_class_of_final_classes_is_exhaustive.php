<?php

declare(strict_types=1);

final class ExhaustiveSwitchBar {}

final class ExhaustiveSwitchBaz {}

class ExhaustiveSwitchOpen {}

function switch_over_get_class_of_final_classes(ExhaustiveSwitchBar|ExhaustiveSwitchBaz $instance): string
{
    switch (get_class($instance)) {
        case ExhaustiveSwitchBar::class:
            return 'bar';
        case ExhaustiveSwitchBaz::class:
            return 'baz';
    }
}

// @mago-expect analysis:missing-return-statement
function switch_over_get_class_of_open_class(ExhaustiveSwitchOpen|ExhaustiveSwitchBar $instance): string
{
    switch (get_class($instance)) {
        case ExhaustiveSwitchOpen::class:
            return 'open';
        case ExhaustiveSwitchBar::class:
            return 'bar';
    }
}
