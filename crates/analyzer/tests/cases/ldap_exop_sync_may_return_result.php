<?php

function takes_result(LDAP\Result $result): void
{
}

function sync(LDAP\Connection $connection): void
{
    $result = ldap_exop_sync($connection, '1.2.3');
    if (!is_bool($result)) {
        takes_result($result);
    }
}
