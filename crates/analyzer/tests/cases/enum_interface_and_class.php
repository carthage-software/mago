<?php

declare(strict_types=1);

interface HasLabel {}

class Label implements HasLabel {}

function check_enum(UnitEnum $enum): void
{
    // @mago-expect analysis:impossible-condition
    if ($enum instanceof Label) {
        echo 'never';
    }

    // @mago-expect analysis:impossible-condition
    if ($enum instanceof Stringable) {
        echo 'never';
    }

    // @mago-expect analysis:impossible-condition
    if ($enum instanceof Throwable) {
        echo 'never';
    }

    if ($enum instanceof HasLabel) {
        echo $enum->name;
    }
}

function check_class(Label $label, HasLabel $has_label): void
{
    // @mago-expect analysis:impossible-condition
    if ($label instanceof UnitEnum) {
        echo 'never';
    }

    if ($has_label instanceof UnitEnum) {
        echo $has_label->name;
    }
}
