<?php

declare(strict_types=1);

enum GetClassOfEnumSuit
{
    case Hearts;
}

final class GetClassOfEnumOther {}

/** @param class-string<GetClassOfEnumSuit> $class */
function get_class_of_enum_takes(string $class): void {}

/** @return class-string<GetClassOfEnumSuit>|class-string<GetClassOfEnumOther> */
function get_class_of_enum(GetClassOfEnumSuit $suit, GetClassOfEnumSuit|GetClassOfEnumOther $either): string
{
    get_class_of_enum_takes(get_class($suit));
    get_class_of_enum_takes(get_class(GetClassOfEnumSuit::Hearts));

    return get_class($either);
}
