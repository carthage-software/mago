<?php

enum Suit
{
    case Hearts;
    case Spades;
}

final class O {}

/**
 * @template T of Suit
 * @param T $template
 *
 * @mago-ignore analysis:false-operand,null-operand,redundant-comparison
 */
function compare(Suit $suit, bool $bool, Suit|O $object, mixed $template): void
{
    \Mago\confirm(Suit::Hearts > false, 'false');
    \Mago\confirm(false <= $suit, 'false');
    \Mago\confirm($suit >= true, 'false');
    \Mago\confirm($suit < $bool, 'false');
    \Mago\confirm(false < $object, 'bool');
    \Mago\confirm(false < $template, 'bool');
    \Mago\confirm(null < $suit, 'true');
    \Mago\confirm(false <=> $suit, 'int(1)');
    \Mago\confirm($suit <=> true, 'int(1)');
    \Mago\confirm(false <=> $object, 'int(-1)|int(0)|int(1)');
}
