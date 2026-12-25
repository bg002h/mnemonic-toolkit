printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | MS1=ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f $MNEMONIC_BIN verify-bundle --network mainnet --scheme bip84 --json \
      --slot @0.phrase=- \
      --ms1 @env:MS1 \
      --mk1 mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l \
      --mk1 mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn \
      --md1 md1pean9ssqyq802gggqpsq95peutks2z4qsjjn5z4jrwwujkrfcn5x7u88nrnyrygv \
      --md1 md1pean9ss99gtpr98q8s808l6szjkxjt6r83rk2jg0cqns0f30mtxq4agmphnztunt \
      --md1 md1pean9ssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xclsk42kngjkxqx 2>/dev/null | jq .
