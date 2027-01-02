<?php

declare(strict_types=1);

namespace GetClassOfAFinalClassIsItsName;

final class Solo {}

final class Duo {}

class Open {}

enum Suit
{
    case Hearts;
}

function names(Solo $solo, Solo|Duo $either, Solo|Open $any, Suit $suit): void
{
    \Mago\confirm(get_class($solo), "class-string('GetClassOfAFinalClassIsItsName\Solo')");
    \Mago\confirm(
        get_class($either),
        "class-string('GetClassOfAFinalClassIsItsName\Duo')|class-string('GetClassOfAFinalClassIsItsName\Solo')",
    );
    \Mago\confirm(
        get_class($any),
        'class-string<GetClassOfAFinalClassIsItsName\Open>|class-string<GetClassOfAFinalClassIsItsName\Solo>',
    );
    \Mago\confirm(get_class($suit), "class-string('GetClassOfAFinalClassIsItsName\Suit')");
}

function is_never_another(Solo $solo): void
{
    // @mago-expect analysis:redundant-comparison,impossible-condition
    if (get_class($solo) !== Solo::class) {
        echo 'never';
    }
}

function tells_them_apart(Solo|Duo $either): Duo
{
    if (get_class($either) === Solo::class) {
        return new Duo();
    }

    return $either;
}

function may_be_another(Open $open): bool
{
    return get_class($open) !== Open::class;
}
