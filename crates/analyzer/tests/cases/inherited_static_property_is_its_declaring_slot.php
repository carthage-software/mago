<?php

declare(strict_types=1);

/**
 * @param-out ?int $value
 */
function inherited_static_property_set(?int &$value, int $input): void
{
    $value = $input > 0 ? $input : null;
}

class InheritedStaticPropertyBase
{
    public static ?int $value = null;

    /** @var array{k: ?int} */
    public static array $items = ['k' => null];
}

final class InheritedStaticPropertyChild extends InheritedStaticPropertyBase {}

function inherited_static_property_is_its_declaring_slot(bool $flag): void
{
    if ($flag && InheritedStaticPropertyChild::$value === null) {
        return;
    }

    InheritedStaticPropertyBase::$value = null;

    // @mago-expect analysis:redundant-comparison,redundant-logical-operation
    if ($flag && InheritedStaticPropertyChild::$value === null) {
        echo 'null';
    }
}

function inherited_static_item_is_its_declaring_slot(bool $flag): void
{
    if ($flag && InheritedStaticPropertyChild::$items['k'] === null) {
        return;
    }

    inherited_static_property_set(InheritedStaticPropertyBase::$items['k'], 0);

    if ($flag && InheritedStaticPropertyChild::$items['k'] === null) {
        echo 'null';
    }
}
