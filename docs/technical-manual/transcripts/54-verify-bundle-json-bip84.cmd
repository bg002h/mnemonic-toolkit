printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | MS1=ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f $MNEMONIC_BIN verify-bundle --network mainnet --scheme bip84 --json \
      --slot @0.phrase=- \
      --ms1 @env:MS1 \
      --mk1 mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l \
      --mk1 mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn \
      --md1 md1p4rspqsqyq802gggqpsq95peutks2x4zslhn90d555aq4vsmnhy4s6mew0chc9pj5w7 \
      --md1 md1p4rspqs9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nnwn0lgrgu5ya0 \
      --md1 md1p4rspqsgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xcljxz393hhvwmx 2>/dev/null | jq .
