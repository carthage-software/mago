<?php

declare(strict_types=1);

#[\Deprecated(since: '9.0')]
function deprecated_since_php84_user_function(): void
{
}

function deprecated_since_php84(SplFixedArray $array, CurlHandle $handle, ReflectionMethod $method): void
{
    curl_close($handle);
    $method->setAccessible(true);
    echo DATE_RFC7231;
    echo DateTimeInterface::RFC7231;
    echo doubleval('1.5');

    /** @mago-expect analysis:deprecated-method */
    $array->__wakeup();

    /** @mago-expect analysis:deprecated-function */
    deprecated_since_php84_user_function();
}
