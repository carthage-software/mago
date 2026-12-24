<?php

declare(strict_types=1);

/**
 * @extends ArrayObject<array-key, mixed>
 */
class ExchangingStore extends ArrayObject
{
    public function exchangeArray(object|array $array): array
    {
        return parent::exchangeArray($array);
    }
}

function exchange_with_int(ArrayObject $object): void
{
    $object->exchangeArray(5); // @mago-expect analysis:invalid-argument
}
